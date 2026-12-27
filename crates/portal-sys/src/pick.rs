//! Windows' own file dialog, for files and folders alike (Mission 12, item 31).
//!
//! It lets people mark folders among files, and then hands over the files alone, without a word about the
//! folders. With only a folder marked, its key opens that folder. So when the key is pressed, the dialog's
//! own list is asked what's marked: what's marked is what's added.
//!
//! Everything else stays the dialog's: a folder that's double-clicked opens, and what somebody types into
//! the line below counts as what they typed.

use std::path::PathBuf;

/// What was picked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picked {
    pub paths: Vec<PathBuf>,
    /// So many were marked, too, and have no place on a disk (a phone's folder, say).
    pub left_out: usize,
}

/// Does the list count, and not the dialog's own idea of it? `folders`: how many of what's marked are
/// folders; `typed`: something was typed into the line below since it was marked.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has this dialog; tried on every system"))]
fn list_counts(folders: usize, typed: bool) -> bool {
    folders > 0 && !typed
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
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH, SetWindowSubclass,
    };
    use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK, PostMessageW, WM_APP, WM_COMMAND};
    use windows::core::{GUID, HSTRING, Interface, PWSTR, Ref, implement};

    use super::{Picked, list_counts};
    use crate::windows::{Com, to_io_error};

    /// The dialog's list of what's in the folder.
    const SID_SFOLDERVIEW: GUID = GUID::from_u128(0xcde725b0_ccc9_4519_917e_325d72fab4ce);
    /// Something else is marked now, and the dialog is through with it.
    const MARKED: u32 = WM_APP + 0x3d;
    /// The folder that something was picked from last, if the dialog doesn't know: to it that was a Cancel.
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
            if let Some(picked) = open.picked.take() {
                let folder = dialog.GetFolder().and_then(|f| f.GetDisplayName(SIGDN_FILESYSPATH)).ok();
                *FOLDER.lock().unwrap_or_else(|e| e.into_inner()) = folder.map(|f| PathBuf::from(text(f)));
                return Ok(Some(picked));
            }
            if shown.is_ok() {
                FOLDER.lock().unwrap_or_else(|e| e.into_inner()).take(); // (it remembers that one itself)
            }
            match shown {
                Ok(()) => read(&dialog.GetResults()?).map(|(picked, _)| Some(picked)),
                Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Ok(None),
                Err(e) => Err(e),
            }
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
    }

    impl Open {
        fn of(dialog: &IFileOpenDialog) -> Self {
            Self { dialog: dialog.clone(), window: Cell::new(None), line: RefCell::new(None), picked: Cell::new(None) }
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

        /// The key was pressed. True: what's marked is what was picked, and the dialog can close.
        fn take(&self) -> bool {
            // SAFETY: the dialog's own list, on its own thread.
            let marked = unsafe {
                self.dialog
                    .cast::<IServiceProvider>()
                    .and_then(|s| s.QueryService::<IFolderView2>(&SID_SFOLDERVIEW))
                    .and_then(|list| list.GetSelection(false))
                    .and_then(|items| read(&items))
            };
            // (nothing is marked: the line below counts)
            let Ok((picked, folders)) = marked else { return false };
            let typed = self.line.borrow().as_ref().is_some_and(|then| Some(then) != self.line_now().as_ref());
            if !list_counts(folders, typed) {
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
            return LRESULT(0);
        }
        // SAFETY: to the dialog's own window, or passed on as it came.
        unsafe {
            if message == WM_COMMAND && w.0 as u32 == IDOK.0 as u32 && open.take() {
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

    /// Their paths, and how many are folders. (A zip is a folder to File Explorer, and a file to people. A
    /// shortcut stands for what it leads to, as the dialog itself takes it.)
    unsafe fn read(items: &IShellItemArray) -> windows::core::Result<(Picked, usize)> {
        let (mut picked, mut folders) = (Picked::default(), 0);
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
                folders += usize::from(is(&item, SFGAO_FOLDER) && !is(&item, SFGAO_STREAM));
                match item.GetDisplayName(SIGDN_FILESYSPATH) {
                    Ok(path) => picked.paths.push(PathBuf::from(text(path))),
                    Err(_) => picked.left_out += 1,
                }
            }
        }
        Ok((picked, folders))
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
    fn the_list_counts_when_a_folder_is_marked_and_nothing_was_typed_since() {
        assert!(list_counts(1, false), "a folder alone, or among files");
        assert!(!list_counts(0, false), "only files: the dialog hands them over itself");
        assert!(!list_counts(2, true), "what somebody typed is what they want");
    }
}
