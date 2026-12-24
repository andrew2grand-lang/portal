//! The log's sentences (`says.txt`), and which of them a line is.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::LazyLock;

/// What stands in a sentence besides its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Thing {
    Computer,
    Computers,
    File,
    What,
    Place,
    Path,
    Address,
    App,
    Types,
    Mark,
    Size,
    Number,
    Version,
    Words,
    /// A sentence somebody was told: what stands in quotes in it is a name
    Said,
}

impl Thing {
    fn named(name: &str) -> Thing {
        match name {
            "computer" => Thing::Computer,
            "computers" => Thing::Computers,
            "file" => Thing::File,
            "what" => Thing::What,
            "place" => Thing::Place,
            "path" => Thing::Path,
            "address" => Thing::Address,
            "app" => Thing::App,
            "types" => Thing::Types,
            "mark" => Thing::Mark,
            "size" => Thing::Size,
            "n" => Thing::Number,
            "version" => Thing::Version,
            "words" => Thing::Words,
            "said" => Thing::Said,
            other => panic!("says.txt: there's no {{{other}}}"),
        }
    }

    /// Could it be this? What's shown as it is has to look exactly as it
    /// should; what's hidden can be anything.
    fn can_be(self, text: &str) -> bool {
        match self {
            Thing::Address => address(text).is_some(),
            Thing::Size => is_size(text),
            Thing::Number => is_number(text),
            Thing::Version => is_version(text),
            // (a copy can have no type at all)
            Thing::Words | Thing::Said | Thing::Types => true,
            _ => !text.is_empty(),
        }
    }

    /// Of two ways to read it, the one with the longer name: "Offered letter
    /// to Bob.pdf to Desk PC" is about one file.
    fn takes_most(self) -> bool {
        matches!(self, Thing::File | Thing::What | Thing::Place | Thing::Path | Thing::App | Thing::Types)
    }
}

/// A piece of a sentence. Of a line: `Thing` with what stands there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Piece<T> {
    Text(String),
    Thing(Thing, T),
}

#[derive(Debug)]
struct Sentence {
    pieces: Vec<Piece<()>>,
    /// How many letters of it are fixed: of two that fit, the one with more wins
    fixed: usize,
    /// Nothing in brackets ever comes after it: brackets at the end are the name's
    closed: bool,
}

impl Sentence {
    fn of(text: &str) -> Sentence {
        let (text, closed) = text.strip_suffix('$').map_or((text, false), |t| (t, true));
        let pieces = pieces(text);
        let fixed = pieces.iter().map(|p| if let Piece::Text(t) = p { t.len() } else { 0 }).sum();
        Sentence { pieces, fixed, closed }
    }
}

pub(super) struct Says {
    by_tag: HashMap<String, Vec<Sentence>>,
    /// Why a transfer stopped, as the window says it: without the technical part
    reasons: Vec<Sentence>,
    /// Every word in it: Ithmo's own
    words: HashSet<String>,
}

pub(super) static SAYS: LazyLock<Says> = LazyLock::new(|| Says::parse(include_str!("says.txt")));

/// Reading a line gives up after so many steps (a name made to be difficult);
/// then it's shown like a line nobody knows.
const STEPS: u32 = 20_000;

impl Says {
    fn parse(table: &str) -> Says {
        let mut says = Says { by_tag: HashMap::new(), reasons: Vec::new(), words: HashSet::new() };
        for line in table.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Some(words) = line.strip_prefix("+ ") {
                says.learn(words);
                continue;
            }
            let (tag, text) = line.split_once(' ').unwrap_or_else(|| panic!("says.txt: no sentence in {line:?}"));
            for one in either(text) {
                let sentence = Sentence::of(&one);
                for p in &sentence.pieces {
                    if let Piece::Text(t) = p {
                        says.learn(t);
                    }
                }
                says.by_tag.entry(tag.to_owned()).or_default().push(sentence);
                if tag == "stop" {
                    says.reasons.push(Sentence::of(split_detail(&one).0));
                }
            }
        }
        for sentences in says.by_tag.values_mut().chain([&mut says.reasons]) {
            sentences.sort_by_key(|s| std::cmp::Reverse(s.fixed));
        }
        says
    }

    fn learn(&mut self, text: &str) {
        for token in text.split_whitespace() {
            let core = core(token);
            for word in std::iter::once(core).chain(core.split(SPLITS)).filter(|w| w.chars().any(char::is_alphabetic)) {
                self.words.insert(plain(word));
            }
        }
    }

    /// One of Ithmo's own words?
    pub fn is_word(&self, word: &str) -> bool {
        self.words.contains(&plain(word))
    }

    pub fn is_tag(&self, tag: &str) -> bool {
        tag != "log" && self.by_tag.contains_key(tag)
    }

    /// The sentence `text` is, with what stands in its places. `known`: is
    /// this the name of a computer? What stands in brackets after a sentence
    /// is its technical part.
    pub fn read<'t>(&self, tag: &str, text: &'t str, known: &dyn Fn(&str) -> bool) -> Option<Vec<Piece<&'t str>>> {
        find(self.by_tag.get(tag)?, text, known)
    }

    /// The same for why a transfer stopped, as the window says it.
    pub fn read_reason<'t>(&self, text: &'t str, known: &dyn Fn(&str) -> bool) -> Option<Vec<Piece<&'t str>>> {
        find(&self.reasons, text, known)
    }

    /// For the tests: every sentence, one way of saying each.
    pub fn all(&self) -> Vec<String> {
        let say = |s: &Sentence| -> String {
            s.pieces
                .iter()
                .map(|p| match p {
                    Piece::Text(t) => t.clone(),
                    Piece::Thing(t, ()) => format!("{{{t:?}}}"),
                })
                .collect()
        };
        let mut all: Vec<String> =
            self.by_tag.iter().flat_map(|(tag, list)| list.iter().map(move |s| format!("{tag} {}", say(s)))).collect();
        all.sort();
        all
    }
}

fn find<'t>(sentences: &[Sentence], text: &'t str, known: &dyn Fn(&str) -> bool) -> Option<Vec<Piece<&'t str>>> {
    let (body, detail) = split_detail(text);
    for s in sentences {
        let has_name = s.pieces.iter().any(|p| matches!(p, Piece::Thing(Thing::Computer | Thing::Computers, ())));
        for sure in if has_name { &[true, false][..] } else { &[false][..] } {
            let name = |t: &str| !sure || known(t);
            if let Some(detail) = detail.filter(|_| !s.closed)
                && let Some(mut read) = fit_all(&s.pieces, body, &name)
            {
                read.extend([Piece::Text(" (".into()), Piece::Thing(Thing::Words, detail), Piece::Text(")".into())]);
                return Some(read);
            }
            if let Some(read) = fit_all(&s.pieces, text, &name) {
                return Some(read);
            }
        }
    }
    None
}

/// "a <b|c> d": "a b d" and "a c d"
fn either(text: &str) -> Vec<String> {
    let Some(from) = text.find('<') else { return vec![text.to_owned()] };
    let to = from + text[from..].find('>').expect("says.txt: < without >");
    let rest = either(&text[to + 1..]);
    text[from + 1..to]
        .split('|')
        .flat_map(|one| rest.iter().map(move |r| format!("{}{one}{r}", &text[..from])))
        .collect()
}

fn pieces(text: &str) -> Vec<Piece<()>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(from) = rest.find('{') {
        let to = from + rest[from..].find('}').expect("says.txt: { without }");
        if from > 0 {
            out.push(Piece::Text(rest[..from].to_owned()));
        }
        out.push(Piece::Thing(Thing::named(&rest[from + 1..to]), ()));
        rest = &rest[to + 1..];
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest.to_owned()));
    }
    out
}

/// "Offered a (2).jpg to Desk PC (3.2 GB)": what stands in the last brackets
/// is the technical part (which may have brackets of its own).
fn split_detail(text: &str) -> (&str, Option<&str>) {
    let Some(inner) = text.strip_suffix(')') else { return (text, None) };
    let mut open = 1;
    for (i, c) in inner.char_indices().rev() {
        match c {
            ')' => open += 1,
            '(' => open -= 1,
            _ => {}
        }
        if open == 0 {
            return match text[..i].strip_suffix(' ') {
                Some(body) => (body, Some(&inner[i + 1..])),
                None => (text, None),
            };
        }
    }
    (text, None)
}

fn fit_all<'t>(pieces: &[Piece<()>], text: &'t str, name: &dyn Fn(&str) -> bool) -> Option<Vec<Piece<&'t str>>> {
    let (mut steps, mut found) = (0, Vec::new());
    fit(pieces, text, name, &mut steps, &mut found).then(|| {
        let mut found = found.into_iter();
        pieces
            .iter()
            .map(|p| match p {
                Piece::Text(t) => Piece::Text(t.clone()),
                Piece::Thing(t, ()) => Piece::Thing(*t, found.next().unwrap_or_default()),
            })
            .collect()
    })
}

/// Do the pieces make up all of `text`? `found`: what stands in each place.
fn fit<'t>(
    pieces: &[Piece<()>],
    text: &'t str,
    name: &dyn Fn(&str) -> bool,
    steps: &mut u32,
    found: &mut Vec<&'t str>,
) -> bool {
    *steps += 1;
    if *steps > STEPS {
        return false;
    }
    let (thing, rest) = match pieces {
        [] => return text.is_empty(),
        [Piece::Text(t), rest @ ..] => {
            return text.strip_prefix(t.as_str()).is_some_and(|text| fit(rest, text, name, steps, found));
        }
        [Piece::Thing(thing, ()), rest @ ..] => (*thing, rest),
    };
    let could = |part: &str| {
        thing.can_be(part)
            && match thing {
                Thing::Computer => name(part),
                Thing::Computers => name(part) || split_names(part, name).is_some(),
                _ => true,
            }
    };
    let mut try_with = |end: usize| {
        let part = &text[..end];
        if !could(part) {
            return false;
        }
        let had = found.len();
        found.push(part);
        if fit(rest, &text[end..], name, steps, found) {
            return true;
        }
        found.truncate(had);
        false
    };
    match rest.first() {
        None => try_with(text.len()),
        Some(Piece::Text(next)) if thing.takes_most() => {
            let ends: Vec<usize> = text.match_indices(next.as_str()).map(|(i, _)| i).collect();
            ends.into_iter().rev().any(&mut try_with)
        }
        Some(Piece::Text(next)) => text.match_indices(next.as_str()).any(|(i, _)| try_with(i)),
        // (two things side by side: says.txt has none, and a test holds it)
        Some(Piece::Thing(..)) => false,
    }
}

/// "Desk PC, Files and Studio": the names in it, when `name` knows each one.
/// (A name may have a comma or an "and" of its own.)
pub(super) fn split_names<'t>(text: &'t str, name: &dyn Fn(&str) -> bool) -> Option<Vec<&'t str>> {
    if name(text) {
        return Some(vec![text]);
    }
    for joint in [", ", " and "] {
        for (i, _) in text.match_indices(joint) {
            if name(&text[..i])
                && let Some(rest) = split_names(&text[i + joint.len()..], name)
            {
                return Some(std::iter::once(&text[..i]).chain(rest).collect());
            }
        }
    }
    None
}

// ---- How things look -------------------------------------------------------

/// Punctuation around a word
const AROUND: &[char] =
    &['(', ')', '[', ']', '{', '}', '“', '”', '"', '‘', '’', '\'', '<', '>', ',', ';', ':', '.', '!', '?', '…'];
/// …and inside what's more than one: "Protocol(TimedOut)", "a/b"
pub(super) const SPLITS: &[char] = &[
    '(', ')', '[', ']', '{', '}', '“', '”', '"', '<', '>', ',', ';', ':', '/', '=', '|', '&', '*', '#', '@', '~', '\\',
];

/// A word without the punctuation around it
pub(super) fn core(token: &str) -> &str {
    token.trim_matches(AROUND)
}

/// As words are compared: "Couldn’t" and "couldn't" are one
fn plain(word: &str) -> String {
    word.trim_matches(AROUND).replace('’', "'").to_lowercase()
}

const UNITS: &[&str] = &["bytes", "KB", "MB", "GB", "TB"];
/// What makes a number one that says how much, whatever line it's in
const MEASURES: &[&str] = &["KB/s", "MB/s", "GB/s", "s", "ms", "min", "h", "%", "×"];

pub(super) fn is_unit(word: &str) -> bool {
    UNITS.contains(&word) || MEASURES.contains(&word)
}

pub(super) fn is_number(text: &str) -> bool {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |s: &str, most: usize| (1..=most).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit());
    digits(whole, 9) && digits(part, 3)
}

pub(super) fn is_size(text: &str) -> bool {
    text.split_once(' ').is_some_and(|(n, unit)| is_number(n) && UNITS.contains(&unit))
}

/// "0.6.0", "0.6.0-beta.4", and what stands there when none was told
pub(super) fn is_version(text: &str) -> bool {
    let number = |s: &str| (1..=4).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit());
    let (version, test) = text.split_once('-').map_or((text, None), |(v, t)| (v, Some(t)));
    let test_build =
        |t: &str| t.split_once('.').is_some_and(|(word, n)| ["alpha", "beta", "rc"].contains(&word) && number(n));
    text == "(no version)"
        || (version.split('.').count() == 3 && version.split('.').all(number) && test.is_none_or(test_build))
}

/// An address, and the port after it: "192.0.2.7:47920", "[fe80::1%5]:47920",
/// a hardware address, a computer's name on its network ("studio.local").
/// What's given back is the same for the same one, however it's written.
pub(super) fn address(text: &str) -> Option<(String, Option<u16>)> {
    let port = |s: &str| s.parse::<u16>().ok();
    if let Some(inner) = text.strip_prefix('[') {
        let (ip, after) = inner.split_once(']')?;
        let ip = ip.split('%').next()?.parse::<IpAddr>().ok()?;
        return match after.strip_prefix(':') {
            Some(p) => Some((ip.to_string(), Some(port(p)?))),
            None => after.is_empty().then(|| (ip.to_string(), None)),
        };
    }
    if let Ok(ip) = text.split('%').next()?.parse::<IpAddr>() {
        return Some((ip.to_string(), None));
    }
    if let Some((ip, p)) = text.rsplit_once(':')
        && let (Ok(ip @ IpAddr::V4(_)), Some(p)) = (ip.parse::<IpAddr>(), port(p))
    {
        return Some((ip.to_string(), Some(p)));
    }
    for sep in [':', '-'] {
        let parts: Vec<&str> = text.split(sep).collect();
        if parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.bytes().all(|c| c.is_ascii_hexdigit())) {
            return Some((parts.concat().to_lowercase(), None));
        }
    }
    let host = text.trim_end_matches('.').to_lowercase();
    host.strip_suffix(".local").is_some_and(|h| !h.is_empty()).then(|| (host.clone(), None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_can_be_read_by_somebody_who_adds_to_it() {
        for s in SAYS.by_tag.values().flatten() {
            assert!(
                s.pieces.windows(2).all(|w| !matches!(w, [Piece::Thing(..), Piece::Thing(..)])),
                "two things side by side can’t be told apart: {s:?}"
            );
        }
        assert_eq!(either("a <b|c> <d|>"), ["a b d", "a b ", "a c d", "a c "]);
    }

    #[test]
    fn the_technical_part_is_the_last_brackets_with_all_that_is_in_them() {
        assert_eq!(split_detail("Offered a (2).jpg to B (3.2 GB)"), ("Offered a (2).jpg to B", Some("3.2 GB")));
        assert_eq!(
            split_detail("Left out a (link (shortcut), skipped)"),
            ("Left out a", Some("link (shortcut), skipped"))
        );
        assert_eq!(split_detail("Refused 2 item(s)"), ("Refused 2 item(s)", None));
        assert_eq!(split_detail("a) b)"), ("a) b)", None));
        assert_eq!(split_detail("no brackets"), ("no brackets", None));
    }

    #[test]
    fn whats_shown_as_it_is_has_to_look_as_it_should() {
        for v in ["0.6.0", "0.6.0-beta.4", "10.12.3", "(no version)"] {
            assert!(is_version(v), "{v}");
        }
        for v in ["0.6", "0.6.0-zebedee.1", "v0.6.0", "0.6.0 ", "Zebedee", "0.6.0-beta", ""] {
            assert!(!is_version(v), "{v}");
        }
        assert!(is_size("3.2 GB") && is_size("945 bytes") && !is_size("3.2 Zebedees") && !is_size("GB"));
        assert!(is_number("44") && is_number("10.1") && !is_number("1e5") && !is_number("0123456789"));
    }

    #[test]
    fn an_address_is_the_same_one_however_it_is_written() {
        let same = |a: &str, b: &str| assert_eq!(address(a).unwrap().0, address(b).unwrap().0, "{a} and {b}");
        same("192.0.2.7:47920", "192.0.2.7");
        same("[fe80::1%5]:47920", "fe80::1");
        same("fe80::1%en0", "fe80:0:0::1");
        same("3c:22:fb:01:02:03", "3C-22-FB-01-02-03");
        same("Studio.local.", "studio.local");
        assert_eq!(address("192.0.2.7:47920").unwrap().1, Some(47920));
        for no in ["2.1", "192.0.2", "Desk PC", "local", ".local", "12:30", "a:b", "192.0.2.7:Zebedee"] {
            assert_eq!(address(no), None, "{no}");
        }
    }
}
