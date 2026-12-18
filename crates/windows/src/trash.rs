//! Sends what is in review to the Recycle Bin, through the same copy engine as
//! the Explorer. If the Recycle Bin cannot take something (the disk has none, or
//! it does not fit), Windows would delete it for good without saying so. Here it
//! is stopped before that happens, so that the user can be asked again.

use std::io;
use std::path::Path;
use std::thread;

use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::UI::Shell::{
    FOF_ALLOWUNDO, FOF_NO_UI, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation,
    IFileOperation, IFileOperationProgressSink, IShellItem, SHCreateItemFromParsingName,
};
use windows::core::{ComObject, HSTRING};

use self::watcher::Watcher;

use swipesort_domain::display_path;

/// How a request to take something out of review ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// It is in the Recycle Bin, where the user can still get it back.
    Recycled,
    /// It is gone for good, as the user asked.
    Deleted,
    /// Nothing was done: the Recycle Bin cannot take it, so it would be deleted
    /// for good. Ask the user before calling [`delete_for_good`].
    WouldBeDeleted,
}

/// Sends a file or a folder to the Recycle Bin, or does nothing at all if it
/// would be deleted for good instead.
pub fn recycle(path: &Path) -> io::Result<Removal> {
    remove(path, Mode::Recycle)
}

/// Deletes a file or a folder without the Recycle Bin. Only after the user has
/// been told that it cannot be undone and has confirmed it.
pub fn delete_for_good(path: &Path) -> io::Result<Removal> {
    remove(path, Mode::Delete)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Recycle,
    Delete,
}

/// The copy engine only works in a single-threaded apartment, so each request
/// runs in a thread of its own, whatever the caller's thread is.
fn remove(path: &Path, mode: Mode) -> io::Result<Removal> {
    let path = display_path(path);
    thread::scope(|scope| {
        scope
            .spawn(|| in_apartment(|| remove_here(&path, mode)))
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("the Recycle Bin thread stopped")))
    })
}

fn in_apartment<T>(work: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    // SAFETY: the thread is new and this call is paired with the one below.
    let started =
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    if started == RPC_E_CHANGED_MODE {
        return Err(io::Error::other("the thread is not single-threaded"));
    }
    started.ok().map_err(to_io)?;
    let result = work();
    // SAFETY: COM was started in this thread, and every object is dropped by now.
    unsafe { CoUninitialize() };
    result
}

fn remove_here(path: &str, mode: Mode) -> io::Result<Removal> {
    // SAFETY: COM is started in this thread.
    let operation: IFileOperation =
        unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_ALL) }.map_err(to_io)?;
    let flags = match mode {
        Mode::Recycle => FOF_NO_UI | FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE,
        Mode::Delete => FOF_NO_UI | FOFX_EARLYFAILURE,
    };
    // SAFETY: the operation is alive and the flags are valid ones.
    unsafe { operation.SetOperationFlags(flags) }.map_err(to_io)?;
    // SAFETY: the text ends in zero and lives until the call returns.
    let item: IShellItem =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }.map_err(to_io)?;
    let watcher = ComObject::new(Watcher::new(mode));
    let sink: IFileOperationProgressSink = watcher.to_interface();
    // SAFETY: the operation and the sink are alive; the sink lives until the end.
    unsafe { operation.DeleteItem(&item, &sink) }.map_err(to_io)?;
    // SAFETY: the operation is alive and has its one item.
    let performed = unsafe { operation.PerformOperations() };

    if watcher.stopped.get() {
        return Ok(Removal::WouldBeDeleted);
    }
    performed.map_err(to_io)?;
    match watcher.result.get() {
        Some(result) if result.is_ok() => Ok(match mode {
            Mode::Recycle => Removal::Recycled,
            Mode::Delete => Removal::Deleted,
        }),
        Some(result) => Err(to_io(result.into())),
        None => Err(io::Error::other("Windows did not remove it")),
    }
}

/// The macro of `windows` writes code that the pedantic lints do not like.
mod watcher {
    #![allow(
        clippy::inline_always,
        clippy::ref_as_ptr,
        reason = "code written by the implement macro"
    )]

    use std::cell::Cell;

    use windows::Win32::Foundation::E_ABORT;
    use windows::Win32::UI::Shell::{
        IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem,
        TSF_DELETE_RECYCLE_IF_POSSIBLE,
    };
    use windows::core::{HRESULT, Ref, implement};

    use super::Mode;

    /// Watches the deletion of the one item and stops it if it would be for good
    /// when the Recycle Bin was asked for.
    #[implement(IFileOperationProgressSink)]
    pub(super) struct Watcher {
        mode: Mode,
        pub(super) stopped: Cell<bool>,
        pub(super) result: Cell<Option<HRESULT>>,
    }

    impl Watcher {
        pub(super) const fn new(mode: Mode) -> Self {
            Self {
                mode,
                stopped: Cell::new(false),
                result: Cell::new(None),
            }
        }
    }

    /// Whether Windows will put it in the Recycle Bin, from the flags it announces.
    pub(super) const fn goes_to_recycle_bin(flags: u32) -> bool {
        flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0.cast_unsigned() != 0
    }

    #[allow(non_snake_case, reason = "the names come from Windows")]
    impl IFileOperationProgressSink_Impl for Watcher_Impl {
        fn PreDeleteItem(
            &self,
            flags: u32,
            _item: Ref<'_, IShellItem>,
        ) -> windows::core::Result<()> {
            if self.mode == Mode::Recycle && !goes_to_recycle_bin(flags) {
                self.stopped.set(true);
                return Err(E_ABORT.into());
            }
            Ok(())
        }

        fn PostDeleteItem(
            &self,
            _flags: u32,
            _item: Ref<'_, IShellItem>,
            result: HRESULT,
            _created: Ref<'_, IShellItem>,
        ) -> windows::core::Result<()> {
            self.result.set(Some(result));
            Ok(())
        }

        fn StartOperations(&self) -> windows::core::Result<()> {
            Ok(())
        }

        fn FinishOperations(&self, _result: HRESULT) -> windows::core::Result<()> {
            Ok(())
        }

        fn PreRenameItem(
            &self,
            _flags: u32,
            _item: Ref<'_, IShellItem>,
            _name: &windows::core::PCWSTR,
        ) -> windows::core::Result<()> {
            Ok(())
        }

        fn PostRenameItem(
            &self,
            _flags: u32,
            _item: Ref<'_, IShellItem>,
            _name: &windows::core::PCWSTR,
            _result: HRESULT,
            _created: Ref<'_, IShellItem>,
        ) -> windows::core::Result<()> {
            Ok(())
        }

        fn PreMoveItem(
            &self,
            _flags: u32,
            _item: Ref<'_, IShellItem>,
            _folder: Ref<'_, IShellItem>,
            _name: &windows::core::PCWSTR,
        ) -> windows::core::Result<()> {
            Ok(())
        }

        fn PostMoveItem(
            &self,
            _flags: u32,
            _item: Ref<'_, IShellItem>,
            _folder: Ref<'_, IShellItem>,
            _name: &windows::core::PCWSTR,
            _result: HRESULT,
            _created: Ref<'_, IShellItem>,
        ) -> windows::core::Result<()> {
            Ok(())
        }

        fn PreCopyItem(
            &self,
            _flags: u32,
            _item: Ref<'_, IShellItem>,
            _folder: Ref<'_, IShellItem>,
            _name: &windows::core::PCWSTR,
        ) -> windows::core::Result<()> {
            Ok(())
        }

        fn PostCopyItem(
            &self,
            _flags: u32,
            _item: Ref<'_, IShellItem>,
            _folder: Ref<'_, IShellItem>,
            _name: &windows::core::PCWSTR,
            _result: HRESULT,
            _created: Ref<'_, IShellItem>,
        ) -> windows::core::Result<()> {
            Ok(())
        }

        fn PreNewItem(
            &self,
            _flags: u32,
            _folder: Ref<'_, IShellItem>,
            _name: &windows::core::PCWSTR,
        ) -> windows::core::Result<()> {
            Ok(())
        }

        fn PostNewItem(
            &self,
            _flags: u32,
            _folder: Ref<'_, IShellItem>,
            _name: &windows::core::PCWSTR,
            _template: &windows::core::PCWSTR,
            _attributes: u32,
            _result: HRESULT,
            _created: Ref<'_, IShellItem>,
        ) -> windows::core::Result<()> {
            Ok(())
        }

        fn UpdateProgress(&self, _total: u32, _done: u32) -> windows::core::Result<()> {
            Ok(())
        }

        fn ResetTimer(&self) -> windows::core::Result<()> {
            Ok(())
        }

        fn PauseTimer(&self) -> windows::core::Result<()> {
            Ok(())
        }

        fn ResumeTimer(&self) -> windows::core::Result<()> {
            Ok(())
        }
    }
}

#[expect(clippy::needless_pass_by_value, reason = "it is given to map_err")]
fn to_io(error: windows::core::Error) -> io::Error {
    let code = error.code().0.cast_unsigned();
    // Errors of Win32 come wrapped as 0x8007xxxx.
    if code & 0xFFFF_0000 == 0x8007_0000 {
        io::Error::from_raw_os_error((code & 0xFFFF).cast_signed())
    } else {
        io::Error::other(error.message())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use super::*;
    use crate::trash::watcher::goes_to_recycle_bin;
    use windows::Win32::UI::Shell::TSF_DELETE_RECYCLE_IF_POSSIBLE;

    #[test]
    fn only_what_windows_will_recycle_is_let_through() {
        let recycle = TSF_DELETE_RECYCLE_IF_POSSIBLE.0.cast_unsigned();
        assert!(goes_to_recycle_bin(recycle));
        assert!(goes_to_recycle_bin(recycle | 0x1));
        assert!(!goes_to_recycle_bin(0));
        assert!(!goes_to_recycle_bin(0x1));
    }

    #[test]
    fn what_does_not_exist_is_an_error_and_nothing_else() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("nothing here");
        assert!(recycle(&missing).is_err());
        assert!(delete_for_good(&missing).is_err());
    }

    /// Puts a file of its own in the real Recycle Bin of this PC, so it only
    /// runs when asked: `cargo test -p swipesort-windows -- --ignored`.
    #[test]
    #[ignore = "it leaves a test file in the Recycle Bin"]
    #[allow(clippy::disallowed_methods, reason = "it creates its own file")]
    fn a_file_goes_to_the_recycle_bin() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("swipesort-prueba-papelera.txt");
        std::fs::write(&file, "SwipeSort").unwrap();
        assert_eq!(recycle(&file).unwrap(), Removal::Recycled);
        assert!(!file.exists());
    }

    #[test]
    #[allow(clippy::disallowed_methods, reason = "it creates its own file")]
    fn a_file_can_be_deleted_for_good() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("gone.txt");
        std::fs::write(&file, "SwipeSort").unwrap();
        assert_eq!(delete_for_good(&file).unwrap(), Removal::Deleted);
        assert!(!file.exists());
    }
}
