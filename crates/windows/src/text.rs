use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};

/// Text as Windows wants it: UTF-16 that ends in zero.
pub(crate) fn to_wide(text: &OsStr) -> io::Result<Vec<u16>> {
    let mut wide: Vec<u16> = text.encode_wide().collect();
    if wide.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a path cannot contain a null character",
        ));
    }
    wide.push(0);
    Ok(wide)
}

/// The text of a buffer that Windows has filled in, up to the first zero.
pub(crate) fn from_wide(buffer: &[u16]) -> OsString {
    let end = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    OsString::from_wide(&buffer[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_survives_the_round_trip() {
        let name = OsString::from_wide(&[0x41, 0xD800, 0x42]);
        assert_eq!(from_wide(&to_wide(&name).unwrap()), name);
    }

    #[test]
    fn a_null_in_the_middle_is_refused() {
        assert!(to_wide(OsStr::new("a\0b")).is_err());
    }
}
