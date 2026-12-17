//! How each type is kept in a column.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use rusqlite::ToSql;
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ValueRef};
use swipesort_domain::{RelativePath, Timestamp};

/// Stores a path as readable text, or as raw units if it is not valid Unicode.
pub(crate) struct SqlPath<'a>(pub(crate) &'a RelativePath);

impl ToSql for SqlPath<'_> {
    fn to_sql(&self, column: Assign<'_>) -> rusqlite::Result<()> {
        let path = self.0.as_path();
        match path.to_str() {
            Some(text) => text.to_sql(column),
            None => raw_units(path).to_sql(column),
        }
    }
}

/// A path read from the database, already checked.
pub(crate) struct StoredPath(pub(crate) RelativePath);

impl FromSql for StoredPath {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let path = match value {
            ValueRef::Text(_) => PathBuf::from(value.as_str()?),
            ValueRef::Blob(units) => PathBuf::from(from_raw_units(units)),
            _ => return Err(FromSqlError::InvalidType),
        };
        RelativePath::new(path)
            .map(Self)
            .map_err(FromSqlError::other)
    }
}

#[cfg(windows)]
fn raw_units(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[cfg(windows)]
fn from_raw_units(bytes: &[u8]) -> OsString {
    use std::os::windows::ffi::OsStringExt;
    let units: Vec<u16> = bytes
        .as_chunks()
        .0
        .iter()
        .map(|unit| u16::from_le_bytes(*unit))
        .collect();
    OsString::from_wide(&units)
}

#[cfg(unix)]
fn raw_units(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(unix)]
fn from_raw_units(bytes: &[u8]) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(bytes.to_vec())
}

/// Reads a value stored by its stable name.
pub(crate) struct Named<T>(pub(crate) T);

impl<T> FromSql for Named<T>
where
    T: FromStr<Err: std::error::Error + Send + Sync + 'static>,
{
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        value
            .as_str()?
            .parse()
            .map(Self)
            .map_err(FromSqlError::other)
    }
}

/// A moment, in microseconds.
pub(crate) struct Moment(pub(crate) Timestamp);

impl ToSql for Moment {
    fn to_sql(&self, column: Assign<'_>) -> rusqlite::Result<()> {
        self.0.as_micros().to_sql(column)
    }
}

impl FromSql for Moment {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        value
            .as_i64()
            .map(|micros| Self(Timestamp::from_micros(micros)))
    }
}
