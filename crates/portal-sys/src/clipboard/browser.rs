//! Passwords copied from a browser (Mission 12, item 24). Browsers mark some of
//! them as private and others not, and a browser can't be on the list of password
//! apps: everything else that people copy comes from it too. But beside what's
//! copied from a page they put the page's address. So what comes from a page of
//! the browser's own, or from no page at all, stays.
//!
//! Measured with the browsers of GitHub's computers (`scripts/browser-markers.mjs`):
//! Chrome and Edge do it for every way a page has, its Copy keys included, and so
//! does Firefox on Windows, but for a picture's "Copy image". On a Mac Firefox and
//! Safari say no page for anything: there nothing tells a password from any other
//! words, so neither is in `BROWSERS`, and Help says so.

/// Where that address stands on a Mac, and on Windows (Chromium's, Firefox's).
pub const MAC_PAGE_TYPE: &str = "org.chromium.source-url";
pub const WINDOWS_PAGE_FORMATS: &[&str] = &["Chromium internal source URL", "text/x-moz-url-priv"];

/// The browsers themselves, by .exe name (Windows) and bundle id (a Mac), lower
/// case; a trailing `*` is a prefix. Never an app that's only made with a
/// browser's engine (msedgewebview2.exe, Slack, Notion).
const BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "arc.exe",
    "chromium.exe",
    "comet.exe",
    "thorium.exe",
    "firefox.exe",
    "librewolf.exe",
    "waterfox.exe",
    "floorp.exe",
    "zen.exe",
    "com.google.chrome*",
    "com.microsoft.edgemac*",
    "com.brave.browser*",
    "com.operasoftware.opera*",
    "com.vivaldi.vivaldi*",
    "company.thebrowser.*",
    "org.chromium.chromium",
    "ai.perplexity.comet",
    "com.openai.atlas",
    "ru.yandex.desktop.yandex-browser",
    "com.naver.whale",
];

/// Of those the ones that are made of Firefox.
const LIKE_FIREFOX: &[&str] = &["firefox.exe", "librewolf.exe", "waterfox.exe", "floorp.exe", "zen.exe"];

/// Pages that only a browser itself has, or an extension in it (many a password
/// manager is one), whoever is in front when a copy is read: on a Mac somebody
/// can be in the next app by then.
///
/// Each of `BROWSERS` by its own word for them: Chrome and Chromium say "chrome:", Yandex' browser says
/// "browser:", those made of Firefox say "about:" (`BROWSER_PAGES`: other programs have pages of that kind, too),
/// and the rest are Chromium with their own name there, and may say "chrome:" as well. Measured are only Chrome's
/// and Edge's; "thorium:" is a guess. A word too many costs nothing: in doubt private wins.
const OWN_PAGES: &[&str] = &[
    "chrome:",
    "edge:",
    "brave:",
    "opera:",
    "vivaldi:",
    "arc:",
    "comet:",
    "whale:",
    "atlas:",
    "browser:",
    "thorium:",
    "chrome-untrusted:",
    "devtools:",
    "chrome-extension:",
    "moz-extension:",
];

/// Other kinds of page that a browser has. An app that isn't one has its own
/// ("vscode-file:", "app:"): on a Mac a browser can be in front by the time a
/// copy from there is read.
const BROWSER_PAGES: &[&str] = &["about:", "data:", "chrome-search:", "chrome-error:", "resource:"];

/// The page in which Chrome and Edge show a PDF is an extension of their own.
const PDF_VIEWER: &str = "chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai/";

/// Why a copy stays here although no app marked it. In the log, and what tells
/// it from a copy that an app did mark (`guessed`).
const OWN_PAGE: &str = "copied on the browser’s own page";
const NO_PAGE: &str = "copied in the browser’s own window";
const NO_APP: &str = "copied before Ithmo looked";
/// A browser that names its pages, but not for everything that's copied from one.
const UNSAID: &str = "copied where no page is named";
/// A picture from such a page. (One without a page goes: `held_back`.)
const PICTURE: &str = "a picture that isn’t from a web page";

/// Who made a copy, as far as that's known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made<'a> {
    /// This app: Windows knows whose a copy is.
    In(Option<&'a str>),
    /// This app was in front when Ithmo looked, half a second later at most:
    /// more than that a Mac can't say.
    Near(Option<&'a str>),
    /// On a Mac, before Ithmo looked at the clipboard: nobody knows.
    Before,
}

impl<'a> Made<'a> {
    pub fn app(self) -> Option<&'a str> {
        if let Made::In(app) | Made::Near(app) = self { app } else { None }
    }
}

/// What stands beside a copy and says where it was made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Beside {
    /// The kind of page a browser says it's from ("https:"): never its address.
    pub page: Option<String>,
    /// A Mac's own way of writing text is there too: no browser of these has it.
    /// (Which app made a copy isn't known there, only which one is in front half
    /// a second later: that can be the browser somebody is about to paste into.)
    pub native: bool,
}

/// Does Ithmo hold this copy back? None: it goes as any other. Else the words
/// for the log, which never say more than the kind of page.
///
/// In doubt it stays: that costs one press on Send anyway, and the other way
/// round a password is given away. **But a password is words.** `picture`: it's
/// a picture and nothing else, and then only a page of the browser's own keeps it
/// here. (On a Mac a screenshot says nothing of itself, only which app is in
/// front: beta.6 held back every one that was made over a browser.)
pub fn held_back(made: Made, beside: &Beside, text: Option<&str>, picture: bool) -> Option<String> {
    let page = beside.page.as_deref();
    let app = made.app().unwrap_or_default().to_ascii_lowercase();
    let own_page = |page: &str| {
        let what = if picture { PICTURE } else { OWN_PAGE };
        Some(format!("{what}, {page}"))
    };
    let browser = is_one(&app);
    match page {
        Some(page) if OWN_PAGES.contains(&page) => own_page(page),
        // Words with nothing beside them that says where they're from
        None if made == Made::Before => {
            let open = beside.native || text.is_none_or(|t| t.trim().is_empty() || is_web_address(t));
            (!open).then(|| NO_APP.to_owned())
        }
        _ if !browser => None,
        Some("https:" | "http:" | "file:" | "read:" | "pdf:") => None,
        Some(page) if matches!(made, Made::In(_)) || BROWSER_PAGES.contains(&page) => own_page(page),
        Some(_) => None,
        // Nothing says where it's from: a screenshot, a link from the address bar, or a password
        None if picture || beside.native || text.is_some_and(is_web_address) => None,
        None => Some(if LIKE_FIREFOX.contains(&&*app) { UNSAID } else { NO_PAGE }.to_owned()),
    }
}

/// Is it one web address, and nothing else? (One with a name and a password in
/// it isn't: that's what this is about.)
fn is_web_address(text: &str) -> bool {
    let text = text.trim();
    let Some((kind, rest)) = text.split_once("://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    (kind.eq_ignore_ascii_case("https") || kind.eq_ignore_ascii_case("http"))
        && host.starts_with(|c: char| c.is_alphanumeric() || c == '[')
        && !host.contains('@')
        && !text.contains(|c: char| c.is_whitespace() || c.is_control())
}

/// Is this one of the browsers themselves?
pub fn is_one(app: &str) -> bool {
    let app = app.to_ascii_lowercase();
    BROWSERS.iter().any(|b| b.strip_suffix('*').map_or(app == *b, |start| app.starts_with(start)))
}

/// Was it Ithmo that took this copy for a private one (`held_back`), and not
/// the app that said so?
pub fn guessed(marker: &str) -> bool {
    [OWN_PAGE, NO_PAGE, NO_APP, UNSAID, PICTURE].iter().any(|ours| marker.starts_with(ours))
}

/// …a picture, then it's no password; or from a browser that doesn't say of everything where it was copied
/// (Firefox: "Copy email address" on a web page has no page).
pub fn of_a_picture(marker: &str) -> bool {
    marker.starts_with(PICTURE)
}
pub fn unsaid(marker: &str) -> bool {
    marker.starts_with(UNSAID)
}

/// …and only because nobody knows who made it? (Then a new copy of the same words is another matter.)
pub fn from_before(marker: &str) -> bool {
    marker.starts_with(NO_APP)
}

/// What kind of page an address is of: "https:", "edge:". Never more of it:
/// this is what the log says, and all that ever leaves the clipboard's code.
pub fn page_kind(address: &str) -> Option<String> {
    let address = address.trim_start();
    // (a document that a page made, a page's source, a page as a reader shows it: "read:" is Edge's
    // word for that, Firefox's is about:reader)
    if let Some(behind) = address.strip_prefix("blob:").or_else(|| address.strip_prefix("view-source:")) {
        return page_kind(behind);
    }
    if address.starts_with("about:reader?") {
        return Some("read:".to_owned());
    }
    if address.get(..PDF_VIEWER.len()).is_some_and(|a| a.eq_ignore_ascii_case(PDF_VIEWER)) {
        return Some("pdf:".to_owned());
    }
    let (kind, _) = address.split_once(':')?;
    let named = kind.len() <= 32
        && kind.starts_with(|c: char| c.is_ascii_alphabetic())
        && kind.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    named.then(|| format!("{}:", kind.to_ascii_lowercase()))
}

/// The same from the bytes on Windows' clipboard, in one or two bytes a letter.
pub fn page_kind_of(bytes: &[u8]) -> Option<String> {
    let start: Vec<u8> = match bytes {
        [_, 0, ..] => bytes.iter().step_by(2).copied().collect(),
        _ => bytes.to_vec(),
    };
    let start: String = start.iter().take(64).take_while(|&&b| b != 0).map(|&b| char::from(b)).collect();
    page_kind(&start)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGE: Option<&str> = Some("msedge.exe");
    const CHROME: Option<&str> = Some("com.google.Chrome");
    /// Eight letters, as the ones in the logs that went across.
    const PASSWORD: Option<&str> = Some("hunter22");

    /// As each system knows it: Windows whose a copy is, a Mac who is in front.
    fn made(app: Option<&str>) -> Made<'_> {
        if app.is_some_and(|a| a.ends_with(".exe")) { Made::In(app) } else { Made::Near(app) }
    }

    fn held_back(app: Option<&str>, page: Option<&str>, text: Option<&str>) -> Option<String> {
        // (no words: it's a picture)
        super::held_back(made(app), &Beside { page: page.map(Into::into), native: false }, text, text.is_none())
    }

    /// The rule is for passwords, and those are words (the owner, 31 December): a screenshot with a browser in front,
    /// Edge's own Web capture. From a page of the browser's own a picture stays, too.
    #[test]
    fn a_picture_goes_unless_its_from_a_page_of_the_browsers_own() {
        for app in [CHROME, EDGE, Some("com.microsoft.edgemac"), Some("com.brave.Browser"), Some("firefox.exe")] {
            assert_eq!(held_back(app, None, None), None, "{app:?}");
            assert_eq!(held_back(app, Some("https:"), None), None, "{app:?}");
        }
        for page in ["edge:", "chrome:", "brave:", "chrome-extension:", "about:"] {
            assert!(held_back(EDGE, Some(page), None).is_some_and(|m| of_a_picture(&m)), "{page}");
        }
        // Neither words nor a picture (formatted words alone): in doubt it stays
        let bare = Beside::default();
        assert_eq!(super::held_back(made(CHROME), &bare, None, false).as_deref(), Some(NO_PAGE));
    }

    /// Every way a copy left a browser in the owner's logs of 7 to 26 December.
    #[test]
    fn a_password_from_a_browser_stays_and_everything_else_goes() {
        let stays = |app, page, text| held_back(app, page, text).is_some();
        // the PC, 09:06:37: Edge's page with the passwords; no mark, but the page is there
        assert!(stays(EDGE, Some("edge:"), PASSWORD));
        // the Mac, 09:30:48 to 09:31:14: five from Chrome's own window, with nothing beside them
        assert!(stays(CHROME, None, PASSWORD));
        // what people copy all day: from pages, with the page beside it
        for app in ["chrome.exe", "msedge.exe", "brave.exe", "com.google.Chrome", "com.microsoft.edgemac"] {
            for page in ["https:", "http:", "file:"] {
                assert!(!stays(Some(app), Some(page), PASSWORD), "{app}, {page}");
            }
            // a link from the address bar has no page
            assert!(!stays(Some(app), None, Some("https://example.com/orders?id=42")), "{app}");
        }
    }

    #[test]
    fn a_web_address_is_one_and_nothing_else() {
        let goes = |text| held_back(CHROME, None, Some(text)).is_none();
        assert!(goes("https://example.com"));
        assert!(goes("http://192.168.1.4:8080/a%20b?c=d#e"));
        assert!(goes("  https://example.com/a  "));
        assert!(goes("HTTPS://EXAMPLE.COM/A"));
        for not_one in [
            "",
            "hunter22",
            "example.com",
            "https://",
            "https://:",
            "https:// hunter22",
            "https://example.com/ hunter22",
            "https://example.com/\nhunter22",
            "somebody@mail.example",
            "ftp://example.com",
            "chrome://settings",
            // a name and a password in an address are what this is about
            "https://somebody:hunter22@shop.example/",
        ] {
            assert!(!goes(not_one), "{not_one}");
        }
    }

    #[test]
    fn the_browsers_own_pages_count_as_private_whatever_was_copied_there() {
        for page in ["edge:", "chrome:", "brave:", "opera:", "vivaldi:", "chrome-extension:", "about:"] {
            assert!(held_back(EDGE, Some(page), Some("https://example.com")).is_some(), "{page}");
        }
        // …by each browser's own word for them, and whoever is in front (second look at item 24)
        for page in ["comet:", "whale:", "atlas:", "browser:", "thorium:"] {
            for app in [Some("com.openai.atlas"), Some("comet.exe"), Some("com.apple.TextEdit"), None] {
                assert!(held_back(app, Some(page), PASSWORD).is_some(), "{page}, {app:?}");
            }
        }
        // …and an extension's in it: many a password manager is one
        for page in ["chrome-extension:", "moz-extension:", "chrome-untrusted:", "devtools:"] {
            for app in [Some("com.apple.TextEdit"), Some("whale.exe"), None] {
                assert!(held_back(app, Some(page), PASSWORD).is_some(), "{page}, {app:?}");
            }
        }
        // but not the one in which Chrome and Edge show a PDF
        let pdf = page_kind("chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai/index.html");
        assert_eq!(held_back(EDGE, pdf.as_deref(), Some("words from a PDF")), None);
        // Copied there, and another program is in front already when it's read (a Mac)
        assert!(held_back(Some("com.apple.TextEdit"), Some("edge:"), PASSWORD).is_some());
        assert!(held_back(None, Some("chrome:"), PASSWORD).is_some());
    }

    /// Only the browsers themselves: apps that are made with a browser's engine
    /// put the same things there, and are left as they were.
    #[test]
    fn apps_that_use_a_browsers_engine_are_left_alone() {
        for app in
            ["msedgewebview2.exe", "slack.exe", "Notion.exe", "claude.exe", "com.tinyspeck.slackmacgap", "notes.exe"]
        {
            for page in [None, Some("https:"), Some("file:"), Some("app:"), Some("vscode-file:")] {
                assert_eq!(held_back(Some(app), page, PASSWORD), None, "{app}, {page:?}");
            }
        }
        assert_eq!(held_back(None, None, PASSWORD), None, "nobody knows whose it is");
        // (nothing beside a copy from Safari says where in it that was made)
        assert_eq!(held_back(Some("com.apple.Safari"), None, PASSWORD), None);
    }

    /// Firefox on Windows says the page as well, for everything copied from one; what's
    /// copied on its page with the passwords has none.
    #[test]
    fn firefox_on_windows_is_told_the_same_way() {
        let firefox = Some("firefox.exe");
        assert!(held_back(firefox, None, PASSWORD).is_some());
        assert!(held_back(firefox, Some("about:"), PASSWORD).is_some());
        assert_eq!(held_back(firefox, Some("https:"), PASSWORD), None);
        assert_eq!(held_back(firefox, Some("read:"), PASSWORD), None);
        assert_eq!(held_back(firefox, None, Some("https://example.com")), None);
        assert_eq!(held_back(firefox, None, None), None, "Copy image on a web page: it says no page for that");
    }

    /// On a Mac nothing says which app made a copy, only which one is in front
    /// half a second later. Words from TextEdit or Notes that somebody is about to
    /// paste into Chrome aren't a password from Chrome.
    #[test]
    fn words_from_a_macs_own_apps_go_though_a_browser_is_in_front_by_then() {
        let native = Beside { page: None, native: true };
        assert_eq!(super::held_back(Made::Near(CHROME), &native, PASSWORD, false), None);
        let page = Beside { page: Some("chrome:".into()), native: true };
        assert!(
            super::held_back(Made::Near(CHROME), &page, PASSWORD, false).is_some(),
            "but never what a browser's own page says it's from"
        );
        // Nor words from an app whose pages are of a kind that no browser has
        for page in ["vscode-file:", "app:", "obsidian:"] {
            assert_eq!(held_back(CHROME, Some(page), PASSWORD), None, "{page}");
            assert!(held_back(EDGE, Some(page), PASSWORD).is_some(), "Windows knows that it's Edge's: {page}");
        }
    }

    /// A copy that was there before Ithmo looked, on a Mac: nobody knows whose it is.
    #[test]
    fn of_a_copy_from_before_ithmo_looked_only_whats_beside_it_tells() {
        let of = |page: Option<&str>, native, text| {
            super::held_back(Made::Before, &Beside { page: page.map(Into::into), native }, text, text.is_none())
        };
        assert_eq!(of(None, false, PASSWORD).as_deref(), Some("copied before Ithmo looked"));
        assert!(guessed(&of(None, false, PASSWORD).unwrap()));
        for (page, native, text) in [
            (None, true, PASSWORD),
            (None, false, Some("https://example.com/a")),
            (None, false, None),
            (Some("https:"), false, PASSWORD),
            (Some("vscode-file:"), false, PASSWORD),
        ] {
            assert_eq!(of(page, native, text), None, "{page:?} {native} {text:?}");
        }
        assert!(of(Some("chrome:"), true, PASSWORD).is_some());
    }

    #[test]
    fn every_browser_of_that_kind_by_its_name_on_both_systems() {
        for app in [
            "chrome.exe",
            "Chrome.exe",
            "msedge.exe",
            "brave.exe",
            "opera.exe",
            "vivaldi.exe",
            "Arc.exe",
            "thorium.exe",
            "zen.exe",
            "librewolf.exe",
            "waterfox.exe",
            "floorp.exe",
            "com.openai.atlas",
            "ru.yandex.desktop.yandex-browser",
            "com.naver.Whale",
            "com.google.Chrome",
            "com.google.Chrome.beta",
            "com.google.Chrome.canary",
            "com.microsoft.edgemac",
            "com.microsoft.edgemac.Beta",
            "com.brave.Browser",
            "com.operasoftware.Opera",
            "com.operasoftware.OperaGX",
            "com.vivaldi.Vivaldi",
            "company.thebrowser.Browser",
            "org.chromium.Chromium",
        ] {
            assert!(held_back(Some(app), None, PASSWORD).is_some(), "{app}");
        }
    }

    #[test]
    fn the_log_says_what_kind_of_page_and_nothing_of_what_was_copied() {
        assert_eq!(
            held_back(EDGE, Some("edge:"), PASSWORD).as_deref(),
            Some("copied on the browser’s own page, edge:")
        );
        assert_eq!(held_back(CHROME, None, PASSWORD).as_deref(), Some("copied in the browser’s own window"));
        for marker in [held_back(EDGE, Some("edge:"), PASSWORD), held_back(CHROME, None, PASSWORD)] {
            assert!(guessed(&marker.unwrap()));
        }
        assert!(!guessed("org.nspasteboard.ConcealedType") && !guessed("copied in com.apple.Passwords"));
        // Of a picture nobody says that it's a password, and Firefox doesn't say where an address was copied
        for (app, page, text, marker) in [
            (EDGE, Some("edge:"), None, "a picture that isn’t from a web page, edge:"),
            (Some("firefox.exe"), None, PASSWORD, "copied where no page is named"),
        ] {
            let held = held_back(app, page, text).unwrap();
            assert_eq!(held, marker);
            assert!(guessed(&held) && of_a_picture(&held) == text.is_none() && unsaid(&held) == text.is_some());
        }
        assert!(![OWN_PAGE, NO_PAGE, NO_APP].iter().any(|m| of_a_picture(m) || unsaid(m)));
    }

    #[test]
    fn of_a_pages_address_only_the_kind_is_kept() {
        let of = |a: &str| page_kind(a);
        assert_eq!(of("https://example.com/orders?id=42#top").as_deref(), Some("https:"));
        assert_eq!(of("edge://settings/autofill/passwords").as_deref(), Some("edge:"));
        assert_eq!(of("CHROME-EXTENSION://abcdef/popup.html").as_deref(), Some("chrome-extension:"));
        assert_eq!(of("about:logins").as_deref(), Some("about:"));
        // a web page in another form is still that page, and a browser's own is still its own
        assert_eq!(of("blob:https://example.com/0f1e").as_deref(), Some("https:"));
        assert_eq!(of("view-source:https://example.com/").as_deref(), Some("https:"));
        assert_eq!(of("blob:chrome://settings/0f1e").as_deref(), Some("chrome:"));
        assert_eq!(of("about:reader?url=https%3A%2F%2Fexample.com").as_deref(), Some("read:"));
        // what isn't an address says nothing
        for not_one in ["", "no address", "my words: they", "1://a", &format!("{}:x", "a".repeat(40))] {
            assert_eq!(of(not_one), None, "{not_one}");
        }
    }

    #[test]
    fn windows_has_it_as_bytes_of_either_width() {
        assert_eq!(page_kind_of(b"edge://settings/passwords\0").as_deref(), Some("edge:"));
        assert_eq!(page_kind_of(b"https://example.com/\0rest of the memory").as_deref(), Some("https:"));
        let wide: Vec<u8> = "chrome://password-manager\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(page_kind_of(&wide).as_deref(), Some("chrome:"));
        assert_eq!(page_kind_of(b""), None);
        assert_eq!(page_kind_of(&[0, 0, 0, 0]), None);
    }
}
