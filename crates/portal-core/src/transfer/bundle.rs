//! macOS bundles travel whole (Mission 08 §1.5).
//!
//! An app is a folder with symlinks inside (`Versions/Current`, a framework's
//! top-level binary link), executable bits and sometimes extended attributes.
//! Sent file by file, every link was left out (Excel.app: 184) and the app
//! didn't run. Now a bundle is **one item**: a tar stream made as it's sent
//! (never a copy on disk), keeping links, permissions and extended
//! attributes. Its exact size is worked out when it's planned, from the same
//! headers, so pausing, resuming and the per-file check work as for any file.
//!
//! A Mac unpacks it into place, refusing anything that would land outside the
//! bundle (a `..` in a path, an absolute path, a link that points outside it,
//! hard links, devices). Elsewhere it's saved as `<name>.tar`.

use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use crate::proto::{Mtime, SkipNote, SkipReason};

/// Folder extensions that are bundles or packages on macOS: shown as one
/// file in Finder and only useful whole.
pub const BUNDLE_EXTS: &[&str] = &[
    "app",
    "framework",
    "bundle",
    "plugin",
    "pkg",
    "mpkg",
    "kext",
    "xpc",
    "appex",
    "qlgenerator",
    "mdimporter",
    "prefpane",
    "saver",
    "component",
    "vst",
    "vst3",
    "aaxplugin",
    "wdgt",
    "rtfd",
    "pages",
    "numbers",
    "key",
    "band",
    "logicx",
    "scptd",
    "photoslibrary",
    "fcpbundle",
    "imovielibrary",
    "playground",
    "xcodeproj",
    "xcworkspace",
];

/// A folder at `path` that travels whole.
pub fn is_bundle(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| BUNDLE_EXTS.iter().any(|b| b.eq_ignore_ascii_case(e)))
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Dir,
    File { src: PathBuf, size: u64 },
    Link { target: String },
}

/// One entry of the stream: its path inside the bundle ("Contents/Info.plist").
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub rel: String,
    pub kind: Kind,
    pub mode: u32,
    pub mtime: Option<Mtime>,
    /// Extended attributes (name, value), kept as they are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub xattrs: Vec<(String, Vec<u8>)>,
}

/// What a bundle will send, in order, and how many bytes that makes.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Layout {
    pub entries: Vec<Entry>,
    pub size: u64,
    /// Regular files inside (for the offer's count).
    pub files: u64,
}

/// Walks a bundle (never following links). Links that point outside it, and
/// anything that isn't a file, folder or link, are left out and noted.
pub fn layout(root: &Path, top: &[String]) -> io::Result<(Layout, Vec<SkipNote>)> {
    let mut entries = Vec::new();
    let mut skipped = Vec::new();
    walk(root, root, top, &mut entries, &mut skipped)?;
    let files = entries.iter().filter(|e| matches!(e.kind, Kind::File { .. })).count() as u64;
    let mut layout = Layout { entries, size: 0, files };
    let mut count = Counter(0);
    write(&layout, &mut count, &mut |_, size| Ok(Box::new(io::repeat(0).take(size))))?;
    layout.size = count.0;
    Ok((layout, skipped))
}

fn walk(root: &Path, dir: &Path, top: &[String], out: &mut Vec<Entry>, skipped: &mut Vec<SkipNote>) -> io::Result<()> {
    let mut items: Vec<_> = std::fs::read_dir(dir)?.filter_map(Result::ok).collect();
    items.sort_by_key(|e| e.file_name());
    for item in items {
        let path = item.path();
        let rel = path.strip_prefix(root).map_err(io::Error::other)?;
        let rel_s: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let note = |reason| SkipNote { path: top.iter().cloned().chain(rel_s.iter().cloned()).collect(), reason };
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            skipped.push(note(SkipReason::Unreadable));
            continue;
        };
        let ft = meta.file_type();
        let base = Entry {
            rel: rel_s.join("/"),
            kind: Kind::Dir,
            mode: mode_of(&meta),
            mtime: crate::transfer::plan::mtime_of(&meta),
            xattrs: xattrs_of(&path),
        };
        if ft.is_symlink() {
            let target = std::fs::read_link(&path)?.to_string_lossy().into_owned();
            if link_stays_inside(&rel_s, &target) {
                out.push(Entry { kind: Kind::Link { target }, xattrs: Vec::new(), ..base });
            } else {
                skipped.push(note(SkipReason::Symlink));
            }
        } else if ft.is_dir() {
            out.push(base);
            walk(root, &path, top, out, skipped)?;
        } else if ft.is_file() {
            out.push(Entry { kind: Kind::File { src: path, size: meta.len() }, ..base });
        } else {
            skipped.push(note(SkipReason::Special));
        }
    }
    Ok(())
}

/// A link at `at` (path parts inside the bundle) to `target` stays inside
/// the bundle: relative, and never climbing above its top.
pub fn link_stays_inside(at: &[String], target: &str) -> bool {
    let t = Path::new(target);
    if target.is_empty() || t.is_absolute() || target.starts_with('/') || target.contains('\\') {
        return false;
    }
    // Where the link sits: its folder's depth.
    let mut depth = at.len().saturating_sub(1) as i64;
    for c in t.components() {
        match c {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    true
}

#[cfg(unix)]
fn mode_of(meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o7777
}

#[cfg(not(unix))]
fn mode_of(meta: &std::fs::Metadata) -> u32 {
    if meta.is_dir() { 0o755 } else { 0o644 }
}

#[cfg(target_vendor = "apple")]
fn xattrs_of(path: &Path) -> Vec<(String, Vec<u8>)> {
    portal_sys::fs::xattrs(path)
}

#[cfg(not(target_vendor = "apple"))]
fn xattrs_of(_: &Path) -> Vec<(String, Vec<u8>)> {
    Vec::new()
}

struct Counter(u64);

impl Write for Counter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 += buf.len() as u64;
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reads exactly `size` bytes of a file, failing if it's shorter (it changed).
pub type Open<'a> = dyn FnMut(&Path, u64) -> io::Result<Box<dyn Read>> + 'a;

/// Writes the stream: the same headers every time for the same layout, so
/// the size worked out by `layout` is the size sent.
pub fn write(layout: &Layout, out: &mut dyn Write, open: &mut Open<'_>) -> io::Result<()> {
    let mut b = tar::Builder::new(out);
    b.mode(tar::HeaderMode::Deterministic);
    for e in &layout.entries {
        if !e.xattrs.is_empty() {
            let pax: Vec<(String, &[u8])> =
                e.xattrs.iter().map(|(n, v)| (format!("SCHILY.xattr.{n}"), v.as_slice())).collect();
            b.append_pax_extensions(pax.iter().map(|(k, v)| (k.as_str(), *v)))?;
        }
        let mut h = tar::Header::new_gnu();
        h.set_mode(e.mode);
        h.set_mtime(e.mtime.map_or(0, |m| m.s.max(0) as u64));
        h.set_uid(0);
        h.set_gid(0);
        match &e.kind {
            Kind::Dir => {
                h.set_entry_type(tar::EntryType::Directory);
                h.set_size(0);
                b.append_data(&mut h, format!("{}/", e.rel), io::empty())?;
            }
            Kind::File { src, size } => {
                h.set_entry_type(tar::EntryType::Regular);
                h.set_size(*size);
                let reader = Exact { inner: open(src, *size)?, left: *size };
                b.append_data(&mut h, &e.rel, reader)?;
            }
            Kind::Link { target } => {
                h.set_entry_type(tar::EntryType::Symlink);
                h.set_size(0);
                b.append_link(&mut h, &e.rel, target)?;
            }
        }
    }
    b.finish()
}

/// Yields exactly `left` bytes, or fails: a file that changed size since it
/// was planned would change the stream's length.
struct Exact {
    inner: Box<dyn Read>,
    left: u64,
}

impl Read for Exact {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Ok(0);
        }
        let want = buf.len().min(self.left as usize);
        let n = self.inner.read(&mut buf[..want])?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "a file in the bundle got shorter"));
        }
        self.left -= n as u64;
        Ok(n)
    }
}

/// Unpacks a received bundle stream at `tar` into a new folder `dest`,
/// refusing anything that would land or point outside it.
pub fn unpack(tar: &Path, dest: &Path) -> io::Result<()> {
    let refuse = |why: String| io::Error::new(io::ErrorKind::InvalidData, why);
    std::fs::create_dir(dest)?;
    let mut ar = tar::Archive::new(std::fs::File::open(tar)?);
    ar.set_preserve_permissions(true);
    ar.set_preserve_mtime(true);
    ar.set_unpack_xattrs(true);
    ar.set_overwrite(false);
    for entry in ar.entries()? {
        let mut e = entry?;
        let path = e.path()?.into_owned();
        let parts: Vec<String> = path
            .components()
            .map(|c| match c {
                Component::Normal(p) => Ok(p.to_string_lossy().into_owned()),
                _ => Err(refuse(format!("a path that leaves the bundle: {}", path.display()))),
            })
            .collect::<io::Result<_>>()?;
        if parts.is_empty() {
            return Err(refuse("an empty path".into()));
        }
        match e.header().entry_type() {
            tar::EntryType::Regular | tar::EntryType::Directory => {}
            tar::EntryType::Symlink => {
                let target = e.link_name()?.ok_or_else(|| refuse("a link without a target".into()))?;
                if !link_stays_inside(&parts, &target.to_string_lossy()) {
                    return Err(refuse(format!("a link that points outside the bundle: {}", path.display())));
                }
            }
            other => return Err(refuse(format!("an entry of a kind that isn't sent: {other:?}"))),
        }
        if !e.unpack_in(dest)? {
            return Err(refuse(format!("a path that leaves the bundle: {}", path.display())));
        }
    }
    Ok(())
}

/// For tests: the bytes a layout streams, reading its files.
pub fn stream(layout: &Layout) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    write(layout, &mut out, &mut |src, _| Ok(Box::new(std::fs::File::open(src)?)))?;
    Ok(out)
}

/// Where a bundle's own folder is, for a received stream at `file`.
pub fn unpacked_name(file: &Path) -> PathBuf {
    file.with_extension(format!("{}.unpacking", file.extension().and_then(|e| e.to_str()).unwrap_or("")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(p: &str) -> Vec<String> {
        p.split('/').map(Into::into).collect()
    }

    #[test]
    fn links_inside_the_bundle_are_kept_and_others_refused() {
        assert!(link_stays_inside(&parts("Versions/Current"), "A"));
        assert!(link_stays_inside(&parts("Tiny"), "Versions/Current/Tiny"));
        assert!(link_stays_inside(&parts("Contents/Frameworks/X.framework/Resources"), "Versions/Current/Resources"));
        assert!(link_stays_inside(&parts("a/b/c"), "../../d"));
        assert!(!link_stays_inside(&parts("a/b/c"), "../../../d"), "climbs above the bundle");
        assert!(!link_stays_inside(&parts("x"), "/etc/passwd"));
        assert!(!link_stays_inside(&parts("x"), ""));
        assert!(!link_stays_inside(&parts("x"), "..\\..\\Windows"));
    }

    /// A raw tar with one entry of `kind` at `path` (and `link` target).
    fn evil(path: &str, kind: tar::EntryType, link: Option<&str>) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut b = tar::Builder::new(&mut out);
            let mut h = tar::Header::new_old();
            h.set_entry_type(kind);
            h.set_size(if kind == tar::EntryType::Regular { 4 } else { 0 });
            h.set_mode(0o644);
            // Written straight into the header: the builder would refuse these.
            h.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
            if let Some(l) = link {
                h.as_old_mut().linkname[..l.len()].copy_from_slice(l.as_bytes());
            }
            h.set_cksum();
            let body: &[u8] = if kind == tar::EntryType::Regular { b"evil" } else { b"" };
            b.append(&h, body).unwrap();
            b.finish().unwrap();
        }
        out
    }

    #[test]
    fn unpacking_refuses_anything_that_leaves_the_bundle() {
        let base = tempfile::tempdir().unwrap();
        let cases = [
            ("../escape.txt", tar::EntryType::Regular, None),
            ("/tmp/ithmo-absolute.txt", tar::EntryType::Regular, None),
            ("Contents/out", tar::EntryType::Symlink, Some("../../..")),
            ("Contents/abs", tar::EntryType::Symlink, Some("/etc")),
            ("Contents/hard", tar::EntryType::Link, Some("Contents/x")),
            ("Contents/dev", tar::EntryType::Char, None),
        ];
        for (i, (path, kind, link)) in cases.into_iter().enumerate() {
            let tar_path = base.path().join(format!("case{i}.tar"));
            std::fs::write(&tar_path, evil(path, kind, link)).unwrap();
            let dest = base.path().join(format!("out{i}/Evil.app"));
            std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
            let r = unpack(&tar_path, &dest);
            assert!(r.is_err(), "{path} was unpacked");
            assert!(!base.path().join("escape.txt").exists());
            assert!(!base.path().join(format!("out{i}/escape.txt")).exists());
        }
        assert!(!std::path::Path::new("/tmp/ithmo-absolute.txt").exists());
    }

    #[test]
    fn the_planned_size_is_the_size_streamed() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Some.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/x"), vec![1u8; 70_001]).unwrap();
        std::fs::write(app.join(format!("Contents/{}", "long-name-".repeat(20))), b"long").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("MacOS/x", app.join("Contents/link")).unwrap();
        let (layout, skipped) = layout(&app, &["Some.app".into()]).unwrap();
        assert!(skipped.is_empty());
        assert_eq!(stream(&layout).unwrap().len() as u64, layout.size);
    }

    #[test]
    fn bundle_names() {
        assert!(is_bundle(Path::new("/Applications/Microsoft Excel.app")));
        assert!(is_bundle(Path::new("Tiny.FRAMEWORK")));
        assert!(!is_bundle(Path::new("Photos")));
        assert!(!is_bundle(Path::new("notes.txt.bak")));
    }
}
