//! Passwords copied from a browser (Mission 12, item 24). Browsers mark some of
//! them as private and others not, and a browser can't be on the list of password
//! apps: everything else that people copy comes from it too. But beside what's
//! copied from a page they put the page's address. So what comes from a page of
//! the browser's own, or from no page at all, stays.
//!
//! Measured with the browsers of GitHub's computers (`scripts/browser-markers.mjs`):
//! Chrome and Edge do it for every way a page has, its Copy keys included, and so
//! does Firefox on Windows, but for a picture's "Copy image". Safari doesn't.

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
    "firefox.exe",
    "com.google.chrome*",
    "com.microsoft.edgemac*",
    "com.brave.browser*",
    "com.operasoftware.opera*",
    "com.vivaldi.vivaldi*",
    "company.thebrowser.*",
    "org.chromium.chromium",
    "ai.perplexity.comet",
];

/// Pages that only a browser itself has, whoever is in front when a copy is
/// read: on a Mac somebody can be in the next app by then.
const OWN_PAGES: &[&str] = &["chrome:", "edge:", "brave:", "opera:", "vivaldi:", "arc:"];

/// Why a copy stays here although no app marked it. In the log, and what tells
/// it from a copy that an app did mark (`guessed`).
const OWN_PAGE: &str = "copied on the browser’s own page";
const NO_PAGE: &str = "copied in the browser’s own window";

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
/// round a password is given away.
pub fn held_back(app: Option<&str>, beside: &Beside, text: Option<&str>) -> Option<String> {
    let page = beside.page.as_deref();
    let app = app.unwrap_or_default().to_ascii_lowercase();
    let browser = BROWSERS.iter().any(|b| b.strip_suffix('*').map_or(app == *b, |start| app.starts_with(start)));
    match page {
        Some(page) if OWN_PAGES.contains(&page) => Some(format!("{OWN_PAGE}, {page}")),
        _ if !browser => None,
        Some("https:" | "http:" | "file:" | "read:") => None,
        Some(page) => Some(format!("{OWN_PAGE}, {page}")),
        // Nothing says where it's from: a link from the address bar, or a password
        None if beside.native || text.is_some_and(is_web_address) => None,
        // (measured: Firefox says no page for a picture from one)
        None if text.is_none() && app == "firefox.exe" => None,
        None => Some(NO_PAGE.to_owned()),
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

/// Was it Ithmo that took this copy for a private one (`held_back`), and not
/// the app that said so?
pub fn guessed(marker: &str) -> bool {
    marker.starts_with(OWN_PAGE) || marker.starts_with(NO_PAGE)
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

    fn held_back(app: Option<&str>, page: Option<&str>, text: Option<&str>) -> Option<String> {
        super::held_back(app, &Beside { page: page.map(Into::into), native: false }, text)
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
        assert!(held_back(CHROME, None, None).is_some(), "a copy without words says nothing for itself");
    }

    #[test]
    fn the_browsers_own_pages_count_as_private_whatever_was_copied_there() {
        for page in ["edge:", "chrome:", "brave:", "opera:", "vivaldi:", "chrome-extension:", "about:"] {
            assert!(held_back(EDGE, Some(page), Some("https://example.com")).is_some(), "{page}");
        }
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
        assert_eq!(super::held_back(CHROME, &native, PASSWORD), None);
        let page = Beside { page: Some("chrome:".into()), native: true };
        assert!(
            super::held_back(CHROME, &page, PASSWORD).is_some(),
            "but never what a browser's own page says it's from"
        );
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
