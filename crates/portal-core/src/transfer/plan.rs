//! Sender side: walk what was dropped, once, into an offer and a file list.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::Metadata;
use std::path::{Path, PathBuf};

use crate::fsafe;
use crate::model::Role;
use crate::proto::{
    CloudPlace, DirEntry, ItemKind, Mtime, NotSent, Offer, OfferItem, SkipNote, SkipReason, TransferId,
};

/// At most this many skip notes travel in an offer (the count is still exact locally).
const MAX_SKIP_NOTES: usize = 1000;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlannedFile {
    pub src: PathBuf,
    pub rel: Vec<String>,
    pub size: u64,
    pub mtime: Option<Mtime>,
    /// A bundle sent whole as one stream (Mission 08 §1.5); `size` is the stream's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle: Option<Box<super::bundle::Layout>>,
    /// It didn't come from the cloud, and nobody waits for it any more: why (Mission 12 §36).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<Behind>,
}

/// Why a file stays behind, and which cloud it should have come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Behind {
    pub why: Option<NotSent>,
    pub cloud: Option<CloudPlace>,
}

impl PlannedFile {
    pub fn name(&self) -> &str {
        self.rel.last().map_or("", String::as_str)
    }

    /// What has to be read for it, and how large that is: itself, or the files in the bundle.
    pub fn sources(&self) -> impl Iterator<Item = (&Path, u64)> {
        let inside = self.bundle.iter().flat_map(|b| &b.entries).filter_map(|e| match &e.kind {
            super::bundle::Kind::File { src, size } => Some((src.as_path(), *size)),
            _ => None,
        });
        let itself = self.bundle.is_none().then_some((self.src.as_path(), self.size));
        itself.into_iter().chain(inside)
    }
}

/// A folder that travels whole (an app, a framework…), at `rel`.
fn bundle_file(src: &Path, rel: Vec<String>, meta: &Metadata, skipped: &mut Vec<SkipNote>) -> Option<PlannedFile> {
    match super::bundle::layout(src, &rel) {
        Ok((layout, notes)) => {
            skipped.extend(notes);
            Some(PlannedFile {
                src: src.to_path_buf(),
                rel,
                size: layout.size,
                mtime: mtime_of(meta),
                bundle: Some(Box::new(layout)),
                behind: None,
            })
        }
        Err(_) => {
            skipped.push(SkipNote::new(rel, SkipReason::Unreadable));
            None
        }
    }
}

#[derive(Clone, Debug)]
pub struct Planned {
    pub offer: Offer,
    pub dirs: Vec<DirEntry>,
    pub files: Vec<PlannedFile>,
    pub skipped: Vec<SkipNote>,
    /// Which of the things that were picked each item was (empty: nobody knows any more).
    pub picked: Vec<usize>,
    /// Where each file ends, counted in bytes from the start.
    ends: Vec<u64>,
}

impl Planned {
    pub fn new(offer: Offer, dirs: Vec<DirEntry>, files: Vec<PlannedFile>, skipped: Vec<SkipNote>) -> Self {
        let ends = files.iter().scan(0, |end, f| {
            *end += f.size;
            Some(*end)
        });
        Self { ends: ends.collect(), offer, dirs, files, skipped, picked: Vec::new() }
    }

    /// How many files are whole within the first `bytes`.
    pub fn files_within(&self, bytes: u64) -> u64 {
        self.ends.partition_point(|end| *end <= bytes) as u64
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.dirs.is_empty()
    }

    /// The files that stay here though they were offered, by their place, and why: they didn't come from the cloud, or
    /// somebody took them off.
    pub fn behind(&self) -> BTreeMap<u64, SkipNote> {
        let note = |f: &PlannedFile| {
            let Behind { why, cloud } = f.behind?;
            Some(SkipNote { why, cloud, ..SkipNote::new(f.rel.clone(), SkipReason::Unreadable) })
        };
        self.files.iter().enumerate().filter_map(|(at, f)| Some((at as u64, note(f)?))).collect()
    }

    /// Where each item is on this computer, by the name it goes under (one
    /// whose name was taken goes as "name (2)"). An empty folder isn't here.
    pub fn sources(&self) -> HashMap<&str, &Path> {
        let mut from = HashMap::new();
        for f in &self.files {
            let Some(name) = f.rel.first() else { continue };
            // As many folders up as the file is deep in its item
            if let Some(top) = f.src.ancestors().nth(f.rel.len() - 1) {
                from.entry(name.as_str()).or_insert(top);
            }
        }
        from
    }
}

pub fn mtime_of(meta: &Metadata) -> Option<Mtime> {
    let t = filetime::FileTime::from_last_modification_time(meta);
    Some(Mtime { s: t.unix_seconds(), ns: t.nanoseconds() })
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// `name`, or "name (2).ext", "name (3).ext"… if an earlier item took it
/// (ignoring case and Unicode normalisation, like the receiving disk may).
fn unique_top_name(name: String, is_dir: bool, taken: &mut HashSet<String>) -> String {
    let mut candidate = name.clone();
    let mut n = 2;
    while !taken.insert(fsafe::fold(&candidate)) {
        candidate = fsafe::numbered(&name, n, is_dir);
        n += 1;
    }
    candidate
}

impl Planned {
    /// With names that an older version takes (`fsafe::for_an_older_version`).
    /// Two that become the same get numbers. It's saved so, and stays so.
    pub fn for_an_older_version(mut self) -> Planned {
        let (mut taken, mut named) = (HashSet::new(), HashMap::new());
        for i in &mut self.offer.items {
            let mut name = vec![i.name.clone()];
            fsafe::for_an_older_version(&mut name);
            let name = unique_top_name(name.remove(0), i.kind == ItemKind::Folder, &mut taken);
            named.insert(std::mem::replace(&mut i.name, name.clone()), name);
        }
        let change = |path: &mut Vec<String>| {
            if let Some(top) = path.first_mut()
                && let Some(name) = named.get(top)
            {
                top.clone_from(name);
            }
            fsafe::for_an_older_version(path);
        };
        self.dirs.iter_mut().for_each(|d| change(&mut d.path));
        self.files.iter_mut().for_each(|f| change(&mut f.rel));
        self.skipped.iter_mut().for_each(|n| change(&mut n.path));
        self.counted()
    }
}

/// How much of a plan there was before the last files joined it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Before {
    pub items: usize,
    pub dirs: usize,
    pub files: usize,
    pub skipped: usize,
}

/// Files that join a send that's under way (Mission 11 §3.2).
impl Planned {
    pub fn size(&self) -> Before {
        let (items, skipped) = (self.offer.items.len(), self.skipped.len());
        Before { items, dirs: self.dirs.len(), files: self.files.len(), skipped }
    }

    /// This one with `more` at its end. A name that's taken gets a number.
    pub fn with(&self, more: &Planned) -> Planned {
        let mut taken: HashSet<String> = self.offer.items.iter().map(|i| fsafe::fold(&i.name)).collect();
        let mut named = HashMap::new();
        for i in &more.offer.items {
            let name = unique_top_name(i.name.clone(), i.kind == ItemKind::Folder, &mut taken);
            named.insert(i.name.as_str(), name);
        }
        let in_place = |path: &[String]| -> Vec<String> {
            let top = path.first().map(|p| named.get(p.as_str()).unwrap_or(p).clone());
            top.into_iter().chain(path.iter().skip(1).cloned()).collect()
        };
        let mut all = self.clone();
        all.offer.items.extend(more.offer.items.iter().map(|i| {
            let name = named[i.name.as_str()].clone();
            OfferItem { name, ..i.clone() }
        }));
        all.dirs.extend(more.dirs.iter().map(|d| DirEntry { path: in_place(&d.path), ..d.clone() }));
        all.files.extend(more.files.iter().map(|f| PlannedFile { rel: in_place(&f.rel), ..f.clone() }));
        all.skipped.extend(more.skipped.iter().map(|n| SkipNote { path: in_place(&n.path), ..n.clone() }));
        all.picked = Vec::new(); // (of two lists at once)
        let had = self.offer.items.len();
        let order = in_order(&self.offer).into_iter().chain(in_order(&more.offer).into_iter().map(|at| had + at));
        all.offer.chosen = chosen(&all.offer.items, order.collect());
        all.counted()
    }

    /// As it was before the last ones joined.
    pub fn without_the_last(&self, before: Before) -> Planned {
        let mut p = self.clone();
        let order = in_order(&self.offer).into_iter().filter(|at| *at < before.items).collect();
        p.offer.items.truncate(before.items);
        p.offer.chosen = chosen(&p.offer.items, order);
        p.dirs.truncate(before.dirs);
        p.files.truncate(before.files);
        p.skipped.truncate(before.skipped);
        p.counted()
    }

    /// The offer's sums, made to fit what's in the plan.
    fn counted(self) -> Planned {
        let Planned { mut offer, dirs, files, skipped, picked, .. } = self;
        offer.total_bytes = files.iter().map(|f| f.size).sum();
        (offer.file_count, offer.dir_count) = (files.len() as u64, dirs.len() as u64);
        offer.skipped = skipped.iter().take(MAX_SKIP_NOTES).cloned().collect();
        Planned { picked, ..Planned::new(offer, dirs, files, skipped) }
    }
}

/// Never follows symlinks; skips junk when asked; folders keep their structure.
/// Items picked from different places may share a name: later ones are numbered.
pub fn plan(tid: TransferId, inputs: &[PathBuf], skip_junk: bool) -> std::io::Result<Planned> {
    plan_with(tid, inputs, skip_junk, false)
}

/// The same; `links`: relative links that stay inside the folder sent go too,
/// as links (Mission 08 §1.5: only Mac to Mac, where they mean the same).
pub fn plan_with(tid: TransferId, inputs: &[PathBuf], skip_junk: bool, links: bool) -> std::io::Result<Planned> {
    let mut skipped = Vec::new();
    let mut found = Vec::new();
    let mut taken = HashSet::new();

    for (picked, input) in inputs.iter().enumerate() {
        let meta = match std::fs::symlink_metadata(input) {
            Ok(meta) => meta,
            // Gone by now: the rest go all the same, and it's said (Mission 12 §37)
            Err(_) => {
                skipped.push(SkipNote::new(vec![name_of(input)], SkipReason::Gone));
                continue;
            }
        };
        let ft = meta.file_type();
        let name = if ft.is_file() || ft.is_dir() {
            unique_top_name(name_of(input), ft.is_dir(), &mut taken)
        } else {
            name_of(input)
        };
        if ft.is_symlink() {
            skipped.push(SkipNote::new(vec![name], SkipReason::Symlink));
        } else if ft.is_file() {
            let file = PlannedFile {
                src: input.clone(),
                rel: vec![name.clone()],
                size: meta.len(),
                mtime: mtime_of(&meta),
                bundle: None,
                behind: None,
            };
            found.push(Found { name, picked, bytes: file.size, what: What::File(file) });
        } else if ft.is_dir() && super::bundle::is_bundle(input) {
            if let Some(file) = bundle_file(input, vec![name.clone()], &meta, &mut skipped) {
                found.push(Found { name, picked, bytes: file.size, what: What::File(file) });
            }
        } else if ft.is_dir() {
            let entry = DirEntry { path: vec![name.clone()], mtime: mtime_of(&meta), link: None };
            let inside = walk(input, std::slice::from_ref(&name), skip_junk, links, &mut skipped);
            found.push(Found { picked, ..Found::folder(name, entry, inside) });
        } else {
            skipped.push(SkipNote::new(vec![name], SkipReason::Special));
        }
    }

    // Smallest first (Mission 11 §3.4), and one after another: the list and
    // what happens always agree. From here on the order stays: it's saved
    // with the transfer, and what's added later follows it.
    let (mut items, mut dirs, mut files) = (Vec::new(), Vec::new(), Vec::new());
    found.sort_by(smallest_first);
    let picked: Vec<usize> = found.iter().map(|f| f.picked).collect();
    for one in found {
        let (name, bytes, before) = (one.name.clone(), one.bytes, files.len());
        let kind = match &one.what {
            What::File(f) if f.bundle.is_none() => ItemKind::File,
            _ => ItemKind::Folder,
        };
        let inside = match &one.what {
            What::File(f) => Some(f.bundle.as_ref().map_or(1, |b| b.files)),
            _ => None,
        };
        one.put(&mut dirs, &mut files);
        items.push(OfferItem { name, kind, bytes, files: inside.unwrap_or((files.len() - before) as u64) });
    }

    let (total_bytes, file_count, dir_count) = (0, 0, 0); // (`counted`)
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|at| picked[*at]);
    let (chosen, skipped_there, sender_role) = (chosen(&items, order), Vec::new(), Role::Both);
    let offer = Offer { tid, items, total_bytes, file_count, dir_count, skipped: skipped_there, sender_role, chosen };
    Ok(Planned { offer, dirs, files, skipped, picked, ends: Vec::new() }.counted())
}

/// What one path would send, for the list before sending: its name, kind,
/// size and file count, counted the way `plan` will. None if it can't be
/// read, or it's a link or something else that isn't sent.
pub fn describe(path: &Path, skip_junk: bool) -> Option<OfferItem> {
    describe_with_cloud(path, skip_junk).map(|(item, _)| item)
}

/// The same, with what of it is only in the cloud (Mission 12 §36).
pub fn describe_with_cloud(path: &Path, skip_junk: bool) -> Option<(OfferItem, Option<super::cloud::UpThere>)> {
    let plan = plan(TransferId::from_number(0), &[path.to_path_buf()], skip_junk).ok()?;
    let up = super::cloud::up_there(plan.files.iter().flat_map(PlannedFile::sources));
    Some((plan.offer.items.into_iter().next()?, up))
}

/// One thing that goes, with all that's in it.
struct Found {
    name: String,
    /// Which of the things that were picked (of what's in a folder: nobody asks).
    picked: usize,
    bytes: u64,
    what: What,
}

enum What {
    File(PlannedFile),
    Link(DirEntry),
    Folder(DirEntry, Vec<Found>),
}

impl Found {
    fn folder(name: String, entry: DirEntry, mut inside: Vec<Found>) -> Self {
        inside.sort_by(smallest_first);
        Found { name, picked: 0, bytes: inside.iter().map(|f| f.bytes).sum(), what: What::Folder(entry, inside) }
    }

    /// Onto the lists that are sent, a folder before what's in it.
    fn put(self, dirs: &mut Vec<DirEntry>, files: &mut Vec<PlannedFile>) {
        match self.what {
            What::File(file) => files.push(file),
            What::Link(entry) => dirs.push(entry),
            What::Folder(entry, inside) => {
                dirs.push(entry);
                inside.into_iter().for_each(|f| f.put(dirs, files));
            }
        }
    }
}

/// The offer says of so many things in which order they were chosen: what's shown is among the first (`cover`).
const CHOSEN: usize = 1000;

/// For the offer: these items' places, in the order they were chosen in. Nothing, if that's the order by name.
fn chosen(items: &[OfferItem], order: Vec<usize>) -> Vec<u32> {
    if order.is_sorted_by(|a, b| by_name(&items[*a].name, &items[*b].name).is_le()) {
        return Vec::new();
    }
    order.into_iter().take(CHOSEN).map(|at| at as u32).collect()
}

/// Every item's place, in the order they were chosen in, as the offer says: what it doesn't name follows by name. (So
/// all of them, where it says nothing: an older version, or that is the order.) Both computers go by this.
pub fn in_order(offer: &Offer) -> Vec<usize> {
    let mut left: Vec<Option<&str>> = offer.items.iter().map(|i| Some(i.name.as_str())).collect();
    // (a number that's no place in the list, or comes twice, says nothing)
    let named = |at: &u32| left.get_mut(*at as usize)?.take().map(|_| *at as usize);
    let mut order: Vec<usize> = offer.chosen.iter().filter_map(named).collect();
    let mut rest: Vec<(usize, &str)> = left.iter().enumerate().filter_map(|(at, name)| Some((at, (*name)?))).collect();
    rest.sort_by(|a, b| by_name(a.1, b.1));
    order.extend(rest.into_iter().map(|(at, _)| at));
    order
}

fn smallest_first(a: &Found, b: &Found) -> Ordering {
    a.bytes.cmp(&b.bytes).then_with(|| by_name(&a.name, &b.name))
}

/// Names the way a person orders them: IMG_2 before IMG_10, and capitals make
/// no difference (only between names that are the same otherwise).
pub(super) fn by_name(a: &str, b: &str) -> Ordering {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (mut x, mut y) = (a, b);
    loop {
        let (n, m) = (digits(x), digits(y));
        if n > 0 && m > 0 {
            let ((p, rest), (q, other)) = (x.split_at(n), y.split_at(m));
            let (p, q) = (p.trim_start_matches('0'), q.trim_start_matches('0'));
            match p.len().cmp(&q.len()).then_with(|| p.cmp(q)) {
                Ordering::Equal => (x, y) = (rest, other),
                other => return other,
            }
            continue;
        }
        let (mut p, mut q) = (x.chars(), y.chars());
        match (p.next(), q.next()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) => match c.to_lowercase().cmp(d.to_lowercase()) {
                Ordering::Equal => (x, y) = (p.as_str(), q.as_str()),
                other => return other,
            },
        }
    }
}

/// What's in a folder, in no order yet.
fn walk(dir: &Path, rel: &[String], skip_junk: bool, links: bool, skipped: &mut Vec<SkipNote>) -> Vec<Found> {
    let mut entries: Vec<_> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(Result::ok).collect(),
        Err(_) => {
            skipped.push(SkipNote::new(rel.to_vec(), SkipReason::Unreadable));
            return Vec::new();
        }
    };
    let mut found = Vec::new();
    // (by name, so what's left out is always told in the same order)
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let mut path = rel.to_vec();
        path.push(name.clone());
        // .DS_Store, Thumbs.db and the like: left out without a word (Mission
        // 08 §1.5: "Done · N items left out" counts only what matters).
        if skip_junk && fsafe::is_junk(&name) {
            tracing::debug!("left out a system file: {}", path.join("/"));
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
            skipped.push(SkipNote::new(path, SkipReason::Unreadable));
            continue;
        };
        let ft = meta.file_type();
        if ft.is_symlink() {
            // Inside the folder sent (never above its top), Mac to Mac: kept.
            let target = std::fs::read_link(entry.path()).ok().map(|t| t.to_string_lossy().into_owned());
            match target.filter(|t| links && super::bundle::link_stays_inside(&path[1..], t)) {
                Some(t) => {
                    let entry = DirEntry { path, mtime: None, link: Some(t) };
                    found.push(Found { name, picked: 0, bytes: 0, what: What::Link(entry) });
                }
                None => skipped.push(SkipNote::new(path, SkipReason::Symlink)),
            }
        } else if ft.is_dir() && super::bundle::is_bundle(&entry.path()) {
            if let Some(file) = bundle_file(&entry.path(), path, &meta, skipped) {
                found.push(Found { name, picked: 0, bytes: file.size, what: What::File(file) });
            }
        } else if ft.is_dir() {
            let inside = walk(&entry.path(), &path, skip_junk, links, skipped);
            let entry = DirEntry { path, mtime: mtime_of(&meta), link: None };
            found.push(Found::folder(name, entry, inside));
        } else if ft.is_file() {
            let (src, bundle) = (entry.path(), None);
            let file = PlannedFile { src, rel: path, size: meta.len(), mtime: mtime_of(&meta), bundle, behind: None };
            found.push(Found { name, picked: 0, bytes: file.size, what: What::File(file) });
        } else {
            skipped.push(SkipNote::new(path, SkipReason::Special));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describing_counts_like_sending_does() {
        let dir = tempfile::tempdir().unwrap();
        let photos = dir.path().join("Photos");
        std::fs::create_dir_all(photos.join("2024")).unwrap();
        std::fs::write(photos.join("a.jpg"), [0u8; 300]).unwrap();
        std::fs::write(photos.join("2024/b.jpg"), [0u8; 700]).unwrap();
        std::fs::write(photos.join(".DS_Store"), [0u8; 50]).unwrap();
        let folder = describe(&photos, true).unwrap();
        assert_eq!(
            (folder.name.as_str(), folder.kind, folder.bytes, folder.files),
            ("Photos", ItemKind::Folder, 1000, 2)
        );
        assert_eq!(describe(&photos, false).unwrap().files, 3, "system files count when they're sent");
        let file = describe(&photos.join("a.jpg"), true).unwrap();
        assert_eq!((file.kind, file.bytes, file.files), (ItemKind::File, 300, 1));
        assert!(describe(&dir.path().join("gone.txt"), true).is_none());
    }

    /// Files of these sizes, by path; a path that ends in "/" is an empty folder.
    fn made(files: &[(&str, usize)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, size) in files {
            let at = dir.path().join(path);
            if path.ends_with('/') {
                std::fs::create_dir_all(at).unwrap();
            } else {
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                std::fs::write(at, vec![0u8; *size]).unwrap();
            }
        }
        dir
    }

    fn planned(dir: &tempfile::TempDir, names: &[&str]) -> (Vec<String>, Vec<String>, Vec<String>) {
        let paths: Vec<PathBuf> = names.iter().map(|n| dir.path().join(n)).collect();
        let p = plan(TransferId::from_number(1), &paths, true).unwrap();
        assert_eq!(p.offer.total_bytes, p.files.iter().map(|f| f.size).sum::<u64>());
        assert_eq!((p.offer.file_count, p.offer.dir_count), (p.files.len() as u64, p.dirs.len() as u64));
        (
            p.offer.items.into_iter().map(|i| i.name).collect(),
            p.files.iter().map(|f| f.rel.join("/")).collect(),
            p.dirs.iter().map(|d| d.path.join("/")).collect(),
        )
    }

    /// Mission 11 §3.4: the owner's "doing all the smaller files first,
    /// leaving the big ones for the end".
    #[test]
    fn the_smallest_items_go_first_and_equals_by_name_as_a_person_counts() {
        let dir = made(&[
            ("film.mov", 9000),
            ("IMG_10.jpg", 20),
            ("IMG_2.jpg", 20),
            ("img_3.jpg", 20),
            ("Trip/a.jpg", 500),
            ("Trip/b.jpg", 300),
            ("note.txt", 5),
            ("empty/", 0),
        ]);
        let picked = ["film.mov", "IMG_10.jpg", "Trip", "IMG_2.jpg", "note.txt", "img_3.jpg", "empty"];
        let (items, files, _) = planned(&dir, &picked);
        assert_eq!(items, ["empty", "note.txt", "IMG_2.jpg", "img_3.jpg", "IMG_10.jpg", "Trip", "film.mov"]);
        // An item is finished before the next one starts: list and files agree
        let tops: Vec<&str> = files.iter().map(|f| f.split('/').next().unwrap()).collect();
        let mut seen = tops.clone();
        seen.dedup();
        assert_eq!(seen, ["note.txt", "IMG_2.jpg", "img_3.jpg", "IMG_10.jpg", "Trip", "film.mov"]);
    }

    /// Mission 12 §20: they go smallest first, and the offer says in which order they were chosen.
    #[test]
    fn the_offer_says_what_was_chosen_first() {
        let dir = made(&[("film.mov", 900), ("a.jpg", 50), ("b.jpg", 20), ("c.txt", 5)]);
        let plan = |names: &[&str]| {
            let paths: Vec<PathBuf> = names.iter().map(|n| dir.path().join(n)).collect();
            plan(TransferId::from_number(1), &paths, true).unwrap()
        };
        let chosen = |names: &[&str]| plan(names).offer.chosen;
        // (in the offer: c.txt, b.jpg, a.jpg, film.mov)
        assert_eq!(chosen(&["b.jpg", "film.mov", "a.jpg", "c.txt"]), [1, 3, 2, 0]);
        assert_eq!(chosen(&["c.txt", "b.jpg", "a.jpg", "film.mov"]), [0, 1, 2, 3], "their own order isn't by name");
        assert!(chosen(&["a.jpg", "b.jpg", "c.txt", "film.mov"]).is_empty(), "by name: nothing to say");
        assert!(chosen(&["film.mov"]).is_empty());

        // What joins later was chosen later; and without it, it's the offer that it was
        for first in [["b.jpg", "a.jpg"], ["a.jpg", "b.jpg"]] {
            let (had, more) = (plan(&first), plan(&["film.mov", "c.txt"]));
            let all = had.with(&more);
            let names = |p: &Planned| -> Vec<String> {
                in_order(&p.offer).into_iter().map(|at| p.offer.items[at].name.clone()).collect()
            };
            assert_eq!(names(&all), [first[0], first[1], "film.mov", "c.txt"]);
            assert_eq!(all.without_the_last(had.size()).offer, had.offer);
        }
    }

    #[test]
    fn inside_a_folder_too_and_a_folder_counts_as_what_is_in_it() {
        let dir = made(&[
            ("T/z.raw", 700),
            ("T/deep/one/x.bin", 400),
            ("T/deep/2.txt", 90),
            ("T/deep/10.txt", 90),
            ("T/a.txt", 100),
            ("T/none/", 0),
        ]);
        let (_, files, dirs) = planned(&dir, &["T"]);
        assert_eq!(files, ["T/a.txt", "T/deep/2.txt", "T/deep/10.txt", "T/deep/one/x.bin", "T/z.raw"]);
        // (a folder is made before what's in it)
        assert_eq!(dirs, ["T", "T/none", "T/deep", "T/deep/one"]);
    }

    /// Which of two with one name becomes "(2)" is decided by how they were
    /// picked, as before, not by their size.
    #[test]
    fn names_are_given_in_the_order_they_were_picked() {
        let dir = made(&[("may/report.txt", 50), ("june/report.txt", 5)]);
        let (items, ..) = planned(&dir, &["may/report.txt", "june/report.txt"]);
        assert_eq!(items, ["report (2).txt", "report.txt"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_not_something_to_send() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("real.txt"), b"x").unwrap();
        std::os::unix::fs::symlink(dir.path().join("real.txt"), dir.path().join("link.txt")).unwrap();
        assert!(describe(&dir.path().join("link.txt"), true).is_none());
    }
}
