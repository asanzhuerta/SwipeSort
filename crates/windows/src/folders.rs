use std::path::PathBuf;

use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows_sys::core::GUID;

/// Where Windows keeps one of its known folders, even if the user moved it.
/// `None` if this PC does not have it.
pub(crate) fn known_folder(id: &GUID) -> Option<PathBuf> {
    let mut text = std::ptr::null_mut();
    // SAFETY: `id` and `text` are valid for the whole call, and a null token
    // means the current user.
    let result = unsafe {
        SHGetKnownFolderPath(
            id,
            KF_FLAG_DEFAULT.cast_unsigned(),
            std::ptr::null_mut(),
            &raw mut text,
        )
    };
    let path = (result == 0 && !text.is_null()).then(|| {
        // SAFETY: the call succeeded, so `text` points to text that ends in zero.
        let length = unsafe { wide_length(text) };
        // SAFETY: those `length` units belong to that same text.
        let units = unsafe { std::slice::from_raw_parts(text, length) };
        PathBuf::from(crate::text::from_wide(units))
    });
    // SAFETY: Windows asks to free this memory even on failure, and allows null.
    unsafe { CoTaskMemFree(text.cast()) };
    path
}

/// # Safety
///
/// `text` must point to UTF-16 text that ends in zero.
unsafe fn wide_length(text: *const u16) -> usize {
    let mut end = text;
    let mut length = 0;
    // SAFETY: the caller guarantees that the text ends in zero, and the loop
    // stops there, so `end` always points to a unit of the text.
    while unsafe { end.read() } != 0 {
        // SAFETY: the current unit is not the last one, so there is another.
        end = unsafe { end.add(1) };
        length += 1;
    }
    length
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Shell::FOLDERID_Windows;

    #[test]
    fn it_finds_windows() {
        let expected = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let found = known_folder(&FOLDERID_Windows).unwrap();
        assert_eq!(
            found.to_string_lossy().to_lowercase(),
            expected.to_string_lossy().to_lowercase()
        );
    }

    #[test]
    fn an_unknown_folder_is_not_an_error() {
        assert_eq!(known_folder(&GUID::from_u128(7)), None);
    }
}
