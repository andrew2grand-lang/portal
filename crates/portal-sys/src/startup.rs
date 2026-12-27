//! Ithmo in Windows' list of what starts at login (Settings → Open at login; Mission 12, item 45).
//!
//! It gets into that list, and out of it, only by the switch in Settings (the autostart plugin). What's
//! here looks at the entry that's there: whether Windows really starts it (Task Manager can switch one off
//! without taking it out), and whether the path has quotation marks. The plugin writes
//! `C:\Program Files\Ithmo\Ithmo.exe --hidden` without them, and Windows then tries `C:\Program.exe` first.

/// The same line, with quotation marks round the path of `program` ("Ithmo.exe"). None: it has them, or
/// it isn't a line about that program.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has this list; tried on every system"))]
fn quoted(line: &str, program: &str) -> Option<String> {
    let line = line.trim();
    // (only the plain letters: another one's small form can be longer, and what's found would be elsewhere)
    let end = line.to_ascii_lowercase().find(&format!("\\{}", program.to_ascii_lowercase()))? + 1 + program.len();
    let (path, rest) = (line.get(..end)?, line.get(end..)?);
    let ends_there = rest.is_empty() || rest.starts_with(' ');
    (!path.contains('"') && ends_there).then(|| format!("\"{path}\"{rest}"))
}

/// Has somebody switched it off in Task Manager (or in Windows' settings)? `said`: what those keep about
/// it. The first number is even while it's on (2, 6) and odd while it's off (3, 7); one that they have
/// never touched has none.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has this list; tried on every system"))]
fn switched_off(said: Option<&[u8]>) -> bool {
    said.and_then(|s| s.first()).is_some_and(|first| first % 2 == 1)
}

#[cfg(windows)]
pub use imp::starts;

#[cfg(windows)]
mod imp {
    use std::io;

    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegGetValueW,
        RegSetKeyValueW,
    };
    use windows::core::{HSTRING, PCWSTR, w};

    use super::{quoted, switched_off};

    const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const APPROVED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");

    /// Will Windows start it at login? An entry without quotation marks gets them, if it's on. (One for
    /// everybody can only be changed by an administrator; then it stays as it is.)
    pub fn starts(name: &str, program: &str) -> io::Result<bool> {
        let mut any = false;
        for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            let Some(line) = read(root, RUN, name, RRF_RT_REG_SZ)? else { continue };
            if switched_off(read(root, APPROVED, name, RRF_RT_REG_BINARY)?.as_deref()) {
                continue;
            }
            any = true;
            let wide: Vec<u16> = line.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
            let line = String::from_utf16_lossy(&wide);
            if let Some(right) = quoted(line.trim_end_matches('\0'), program) {
                write(root, name, &right);
            }
        }
        Ok(any)
    }

    fn read(
        root: HKEY,
        key: PCWSTR,
        name: &str,
        kind: windows::Win32::System::Registry::REG_ROUTINE_FLAGS,
    ) -> io::Result<Option<Vec<u8>>> {
        let (name, mut size) = (HSTRING::from(name), 0u32);
        let failed = |e: WIN32_ERROR| io::Error::from_raw_os_error(e.0 as i32);
        // SAFETY: asked for the size first, then for as much as there's room for.
        unsafe {
            match RegGetValueW(root, key, &name, kind, None, None, Some(&mut size)) {
                ERROR_FILE_NOT_FOUND => return Ok(None),
                e if e.is_err() => return Err(failed(e)),
                _ => {}
            }
            let mut room = vec![0u8; size as usize];
            let e = RegGetValueW(root, key, &name, kind, None, Some(room.as_mut_ptr().cast()), Some(&mut size));
            if e.is_err() {
                return Err(failed(e));
            }
            room.truncate(size as usize);
            Ok(Some(room))
        }
    }

    fn write(root: HKEY, name: &str, line: &str) {
        let line: Vec<u16> = line.encode_utf16().chain([0]).collect();
        // SAFETY: a text with its end, and its length in bytes. The entry is there: it gets another line.
        let _ = unsafe {
            let size = size_of_val(&line[..]) as u32;
            RegSetKeyValueW(root, RUN, &HSTRING::from(name), REG_SZ.0, Some(line.as_ptr().cast()), size)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_without_quotation_marks_gets_them_and_keeps_what_follows() {
        let right = |line| quoted(line, "Ithmo.exe");
        assert_eq!(
            right("C:\\Program Files\\Ithmo\\Ithmo.exe --hidden").as_deref(),
            Some("\"C:\\Program Files\\Ithmo\\Ithmo.exe\" --hidden")
        );
        assert_eq!(right("D:\\ITHMO\\ithmo.EXE").as_deref(), Some("\"D:\\ITHMO\\ithmo.EXE\""));
        // the plugin puts a space behind the path also when there's nothing more
        assert_eq!(right("C:\\Ithmo\\Ithmo.exe ").as_deref(), Some("\"C:\\Ithmo\\Ithmo.exe\""));
        // letters whose small form is longer or shorter: the marks still stand where the path ends
        for folder in ["İİİ", "ẞẞ", "KK"] {
            let line = format!("C:\\{folder}\\Ithmo.exe --hidden");
            assert_eq!(quoted(&line, "Ithmo.exe"), Some(format!("\"C:\\{folder}\\Ithmo.exe\" --hidden")));
        }
    }

    #[test]
    fn one_that_is_right_or_isnt_ithmos_stays_as_it_is() {
        let right = |line| quoted(line, "Ithmo.exe");
        assert_eq!(right("\"C:\\Program Files\\Ithmo\\Ithmo.exe\" --hidden"), None);
        assert_eq!(right("C:\\Program Files\\Other\\Other.exe --hidden"), None);
        assert_eq!(right("C:\\Ithmo\\Ithmo.exercise --hidden"), None);
        assert_eq!(right(""), None);
    }

    #[test]
    fn what_task_manager_says_counts() {
        assert!(!switched_off(None), "it has never touched it");
        assert!(!switched_off(Some(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(!switched_off(Some(&[6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(switched_off(Some(&[3, 0, 0, 0, 0x5e, 0x1f, 0x33, 0x44, 0x9a, 0x77, 0xdc, 1])));
        assert!(switched_off(Some(&[3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])), "also without the time it was done");
    }
}
