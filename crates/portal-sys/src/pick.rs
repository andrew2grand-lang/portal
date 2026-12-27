//! Windows' own file dialog, for files and folders alike (Mission 12, item 31).
//!
//! It lets people mark folders among files, and then hands over the files alone, without a word about the
//! folders. With only a folder marked, its key opens that folder. So when the key is pressed, the dialog's
//! own list is asked what's marked: what's marked is what's added.
//!
//! Everything else stays the dialog's: a folder that's double-clicked opens, and so does one that's marked
//! when Enter is pressed in the list. With files marked, too, Enter there goes past the key, and the dialog
//! takes the files: so it's asked once more when it says that it's through. What somebody types into the
//! line below counts as what they typed; if folders are marked then, they aren't added, and that's said.
//! Nothing that was picked goes missing in silence.

use std::path::PathBuf;

/// What was picked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picked {
    pub paths: Vec<PathBuf>,
    /// So many were marked, too, and have no place on a disk (a phone's folder, say).
    pub left_out: usize,
    /// So many folders were marked, too, and the dialog didn't hand them over. None: some may have been, it
    /// couldn't be found out.
    pub folders: Option<usize>,
}

/// The dialog's key was pressed: who decides what was picked?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has this dialog; tried on every system"))]
enum Decides {
    /// Everything that's marked is
    Marked,
    /// The dialog: only files are marked, or a name was typed
    Dialog,
}

/// So many of what's marked are `folders`; `typed`: something was typed into the line below since.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has this dialog; tried on every system"))]
fn decides(folders: usize, typed: bool) -> Decides {
    if folders > 0 && !typed { Decides::Marked } else { Decides::Dialog }
}

/// The dialog is asked twice: when its key is pressed, and when it's through. In between it can let go of what
/// was marked (it looks up a name that was typed), so what was known stays. `before`, `now`: None, it didn't say.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has this dialog; tried on every system"))]
fn still_known(before: Option<Vec<PathBuf>>, now: Option<Vec<PathBuf>>) -> Option<Vec<PathBuf>> {
    match (before, now) {
        (Some(mut all), Some(now)) => {
            let new: Vec<_> = now.into_iter().filter(|f| !all.contains(f)).collect();
            all.extend(new);
            Some(all)
        }
        (before, now) => before.filter(|all| !all.is_empty()).or(now),
    }
}

/// The dialog handed these over. Which of the folders that were marked aren't among them?
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has this dialog; tried on every system"))]
fn missing(folders: &[PathBuf], picked: &[PathBuf]) -> usize {
    folders.iter().filter(|f| !picked.contains(f)).count()
}

#[cfg(windows)]
pub use imp::pick;

#[cfg(windows)]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use std::io;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::Mutex;

    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoTaskMemFree, IServiceProvider,
    };
    use windows::Win32::System::Ole::IOleWindow;
    use windows::Win32::System::SystemServices::{SFGAO_FLAGS, SFGAO_FOLDER, SFGAO_LINK, SFGAO_STREAM};
    use windows::Win32::UI::Shell::{
        BHID_LinkTargetItem, DefSubclassProc, FDE_OVERWRITE_RESPONSE, FDE_SHAREVIOLATION_RESPONSE, FDEOR_DEFAULT,
        FDESVR_DEFAULT, FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileDialog, IFileDialogEvents,
        IFileDialogEvents_Impl, IFileOpenDialog, IFolderView2, IShellItem, IShellItemArray,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, SVGIO_SELECTION, SetWindowSubclass,
    };
    use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK, PostMessageW, WM_APP, WM_COMMAND};
    use windows::core::{GUID, HSTRING, Interface, PWSTR, Ref, implement};

    use super::{Decides, Picked, decides, missing, still_known};
    use crate::windows::{Com, to_io_error};

    /// The dialog's list of what's in the folder.
    const SID_SFOLDERVIEW: GUID = GUID::from_u128(0xcde725b0_ccc9_4519_917e_325d72fab4ce);
    /// Something else is marked now, and the dialog is through with it.
    const MARKED: u32 = WM_APP + 0x3d;
    /// The folder that something was picked from last: it opens there again. (The dialog itself doesn't know
    /// when it was a folder: to it that was a Cancel.)
    static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);

    /// Opens it over this window, and waits until somebody has picked something. None: Cancel. It has a
    /// thread of its own, because the window's must go on.
    pub fn pick(owner: isize, title: &str, key: &str) -> io::Result<Option<Picked>> {
        let (title, key) = (HSTRING::from(title), HSTRING::from(key));
        let dialog = move || {
            let _com = Com::init(COINIT_APARTMENTTHREADED);
            show(HWND(owner as *mut c_void), &title, &key).map_err(to_io_error)
        };
        let own = std::thread::Builder::new().name("ithmo-pick".into()).spawn(dialog)?;
        own.join().unwrap_or_else(|_| Err(io::Error::other("the file dialog ended early")))
    }

    fn show(owner: HWND, title: &HSTRING, key: &HSTRING) -> windows::core::Result<Option<Picked>> {
        // SAFETY: the system's dialog, on a thread that has COM; `open` outlives it.
        unsafe {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM)?;
            dialog.SetTitle(title)?;
            dialog.SetOkButtonLabel(key)?;
            let last = FOLDER.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(last) = last
                && let Ok(folder) =
                    SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(last.as_path()), None)
            {
                let _ = dialog.SetFolder(&folder);
            }
            let open = Rc::new(Open::of(&dialog));
            let heard: IFileDialogEvents = Hears(open.clone()).into();
            let cookie = dialog.Advise(&heard)?;
            let shown = dialog.Show(Some(owner));
            let _ = dialog.Unadvise(cookie);
            let picked = match (open.picked.take(), shown) {
                (Some(picked), _) => picked,
                (None, Ok(())) => {
                    let mut picked = read(&dialog.GetResults()?)?.picked;
                    picked.folders = open.passed_over.take().map(|folders| missing(&folders, &picked.paths));
                    picked
                }
                (None, Err(e)) if e.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
                (None, Err(e)) => return Err(e),
            };
            if let Some(folder) = picked.paths.first().and_then(|p| p.parent()) {
                *FOLDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(folder.to_owned());
            }
            Ok(Some(picked))
        }
    }

    /// The dialog while it's open.
    struct Open {
        dialog: IFileOpenDialog,
        /// Its window is listened to
        window: Cell<Option<HWND>>,
        /// What stood in the line below when something was marked last
        line: RefCell<Option<String>>,
        picked: Cell<Option<Picked>>,
        /// The dialog decides: these folders are marked, too. None: that couldn't be found out.
        passed_over: Cell<Option<Vec<PathBuf>>>,
    }

    impl Open {
        fn of(dialog: &IFileOpenDialog) -> Self {
            Self {
                dialog: dialog.clone(),
                window: Cell::new(None),
                line: RefCell::new(None),
                picked: Cell::new(None),
                passed_over: Cell::new(Some(Vec::new())),
            }
        }

        /// Hears of the key before the dialog does. (It has a window from its first folder on.)
        fn listen(&self) {
            if self.window.get().is_some() {
                return;
            }
            // SAFETY: the dialog's own window, on its own thread; `self` lives until it has closed.
            unsafe {
                let Ok(hwnd) = self.dialog.cast::<IOleWindow>().and_then(|w| w.GetWindow()) else { return };
                if SetWindowSubclass(hwnd, Some(procedure), 1, std::ptr::from_ref(self) as usize).as_bool() {
                    self.window.set(Some(hwnd));
                }
            }
        }

        fn line_now(&self) -> Option<String> {
            // SAFETY: a text the dialog makes for us, freed here.
            unsafe { self.dialog.GetFileName().ok().map(|s| text(s)) }
        }

        fn list(&self) -> windows::core::Result<IFolderView2> {
            // SAFETY: the dialog's own list, on its own thread.
            unsafe { self.dialog.cast::<IServiceProvider>()?.QueryService(&SID_SFOLDERVIEW) }
        }

        /// What's marked: by its list; and if that doesn't say it, by the dialog.
        fn marked(&self) -> windows::core::Result<Marked> {
            // SAFETY: the dialog's own objects, on its own thread.
            unsafe {
                let list = self.list().and_then(|list| match list.ItemCount(SVGIO_SELECTION)? {
                    0 => Ok(Marked::default()),
                    _ => read(&list.GetSelection(false)?),
                });
                list.or_else(|_| read(&self.dialog.GetSelectedItems()?))
            }
        }

        /// The key was pressed: whatever was marked before that is over.
        fn pressed(&self) -> bool {
            self.passed_over.set(Some(Vec::new()));
            self.take()
        }

        /// The key was pressed, or the dialog is through. True: what's marked is what was picked.
        fn take(&self) -> bool {
            let Ok(Marked { picked, folders }) = self.marked() else {
                self.passed_over.set(still_known(self.passed_over.take(), None));
                return false;
            };
            let typed = self.line.borrow().as_ref().is_some_and(|then| Some(then) != self.line_now().as_ref());
            if decides(folders.len(), typed) == Decides::Dialog {
                self.passed_over.set(still_known(self.passed_over.take(), Some(folders)));
                return false;
            }
            self.picked.set(Some(picked));
            true
        }
    }

    unsafe extern "system" fn procedure(h: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, open: usize) -> LRESULT {
        // SAFETY: `show` keeps it until the dialog has closed.
        let open = unsafe { &*(open as *const Open) };
        if message == MARKED {
            *open.line.borrow_mut() = open.line_now();
            open.passed_over.set(Some(Vec::new()));
            return LRESULT(0);
        }
        // SAFETY: to the dialog's own window, or passed on as it came.
        unsafe {
            if message == WM_COMMAND && w.0 as u32 == IDOK.0 as u32 && open.pressed() {
                // It has what it was opened for, and goes by its own Cancel. (`IFileDialog::Close` does
                // nothing from in here: seen on GitHub's Windows)
                let _ = PostMessageW(Some(h), WM_COMMAND, WPARAM(IDCANCEL.0 as usize), LPARAM(0));
                return LRESULT(0);
            }
            DefSubclassProc(h, message, w, l)
        }
    }

    unsafe fn text(s: PWSTR) -> String {
        // SAFETY: a string of the system's, ours to free.
        unsafe {
            let text = s.to_string().unwrap_or_default();
            CoTaskMemFree(Some(s.0.cast()));
            text
        }
    }

    /// What's marked, and the folders among it.
    #[derive(Default)]
    struct Marked {
        picked: Picked,
        folders: Vec<PathBuf>,
    }

    /// Their paths, and which are folders. (A zip is a folder to File Explorer, and a file to people. A
    /// shortcut stands for what it leads to, as the dialog itself takes it.)
    unsafe fn read(items: &IShellItemArray) -> windows::core::Result<Marked> {
        let mut marked = Marked { picked: Picked { folders: Some(0), ..Picked::default() }, folders: Vec::new() };
        // SAFETY: the system's own objects; each text is freed.
        unsafe {
            for i in 0..items.GetCount()? {
                let mut item: IShellItem = items.GetItemAt(i)?;
                let is =
                    |item: &IShellItem, what: SFGAO_FLAGS| item.GetAttributes(what).is_ok_and(|a| a.0 & what.0 != 0);
                if is(&item, SFGAO_LINK)
                    && let Ok(target) = item.BindToHandler::<_, IShellItem>(None, &BHID_LinkTargetItem)
                    && target.GetDisplayName(SIGDN_FILESYSPATH).is_ok_and(|p| PathBuf::from(text(p)).exists())
                {
                    item = target;
                }
                let folder = is(&item, SFGAO_FOLDER) && !is(&item, SFGAO_STREAM);
                let path = item.GetDisplayName(SIGDN_FILESYSPATH).ok().map(|path| PathBuf::from(text(path)));
                if folder {
                    // (one without a place on a disk is known by its name in the list, and never among the picked)
                    let name = || item.GetDisplayName(SIGDN_NORMALDISPLAY).map(|name| PathBuf::from(text(name)));
                    marked.folders.push(path.clone().unwrap_or_else(|| name().unwrap_or_default()));
                }
                match path {
                    Some(path) => marked.picked.paths.push(path),
                    None => marked.picked.left_out += 1,
                }
            }
        }
        Ok(marked)
    }

    #[implement(IFileDialogEvents)]
    struct Hears(Rc<Open>);

    impl IFileDialogEvents_Impl for Hears_Impl {
        fn OnFolderChange(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> {
            self.0.listen();
            Ok(())
        }
        fn OnSelectionChange(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> {
            self.0.listen();
            // (the line below may only change after this)
            if let Some(hwnd) = self.0.window.get() {
                // SAFETY: to the dialog's own window.
                unsafe { PostMessageW(Some(hwnd), MARKED, WPARAM(0), LPARAM(0))? };
            }
            Ok(())
        }
        fn OnFileOk(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> {
            // (it closes by itself from here)
            self.0.take();
            Ok(())
        }
        fn OnFolderChanging(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> windows::core::Result<()> {
            Ok(())
        }
        fn OnShareViolation(
            &self,
            _: Ref<IFileDialog>,
            _: Ref<IShellItem>,
        ) -> windows::core::Result<FDE_SHAREVIOLATION_RESPONSE> {
            Ok(FDESVR_DEFAULT)
        }
        fn OnTypeChange(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> {
            Ok(())
        }
        fn OnOverwrite(
            &self,
            _: Ref<IFileDialog>,
            _: Ref<IShellItem>,
        ) -> windows::core::Result<FDE_OVERWRITE_RESPONSE> {
            Ok(FDEOR_DEFAULT)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_marked_counts_when_a_folder_is_among_it_and_nothing_was_typed_since() {
        assert_eq!(decides(1, false), Decides::Marked, "a folder alone, or among files");
        assert_eq!(decides(0, false), Decides::Dialog, "only files: the dialog hands them over itself");
        assert_eq!(decides(2, true), Decides::Dialog, "what somebody typed is what they want");
    }

    #[test]
    fn what_was_marked_when_the_key_was_pressed_stays_known_when_the_dialog_lets_go_of_it() {
        let [photos, bills] = ["C:\\Photos", "C:\\Bills"].map(PathBuf::from);
        let some = |list: &[&PathBuf]| Some(list.iter().map(|p| (*p).clone()).collect::<Vec<_>>());
        assert_eq!(still_known(some(&[&photos]), some(&[])), some(&[&photos]), "a name was typed, and looked up");
        assert_eq!(still_known(some(&[&photos]), some(&[&photos, &bills])), some(&[&photos, &bills]), "each once");
        assert_eq!(still_known(some(&[]), some(&[&bills])), some(&[&bills]), "Enter in the list: asked only now");
        assert_eq!(still_known(some(&[&photos]), None), some(&[&photos]));
        assert_eq!(still_known(some(&[]), None), None, "it doesn't say: some may be missing");
        assert_eq!(still_known(None, some(&[])), some(&[]), "and then it does");
    }

    #[test]
    fn a_folder_that_the_dialog_passed_over_is_counted() {
        let [photos, bills, note] = ["C:\\Photos", "C:\\Bills", "C:\\note.txt"].map(PathBuf::from);
        assert_eq!(missing(&[photos.clone(), bills.clone()], std::slice::from_ref(&note)), 2);
        assert_eq!(missing(std::slice::from_ref(&photos), &[note, photos.clone()]), 0, "it was typed as well");
        assert_eq!(missing(&[], &[bills]), 0);
    }
}
