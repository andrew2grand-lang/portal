//! Copies made in a browser (Mission 12, item 24). Browsers built on Chromium
//! put the address of the page beside what's copied there. What's copied in the
//! browser's own window has none: a password from the small window under its
//! toolbar, say, which carries no private mark either.

/// Where that address stands on a Mac, and on Windows.
pub const MAC_PAGE_TYPE: &str = "org.chromium.source-url";
pub const WINDOWS_PAGE_FORMAT: &str = "Chromium internal source URL";

/// What kind of page an address is of: "https:", "edge:". Never more of it:
/// this is what the log says, and all that ever leaves the clipboard's code.
pub fn page_kind(address: &str) -> Option<String> {
    let (kind, _) = address.trim_start().split_once(':')?;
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

    #[test]
    fn of_a_pages_address_only_the_kind_is_kept() {
        let of = |a: &str| page_kind(a);
        assert_eq!(of("https://example.com/orders?id=42#top").as_deref(), Some("https:"));
        assert_eq!(of("edge://settings/autofill/passwords").as_deref(), Some("edge:"));
        assert_eq!(of("CHROME-EXTENSION://abcdef/popup.html").as_deref(), Some("chrome-extension:"));
        assert_eq!(of("about:blank").as_deref(), Some("about:"));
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
