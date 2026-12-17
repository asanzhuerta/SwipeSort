use std::fmt;
use std::str::FromStr;

use crate::text_enum::UnknownName;
use crate::zones::{Conflict, ZoneReason};

/// Why something was not done. Every "no" has a reason the user can read (RN-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Blocked {
    /// It is in a protected folder.
    Protected(ZoneReason),
    /// It holds a protected folder.
    ContainsProtected(ZoneReason),
    /// It is no longer there.
    Missing,
    /// It is not as it was when the user decided.
    Changed,
    /// A program has it open.
    InUse,
    /// Windows does not allow changing it.
    AccessDenied,
    /// Part of its content could not be read, so nobody knows what it holds.
    Unreadable,
    /// There is already something with that name.
    NameTaken,
    /// It is already there.
    AlreadyThere,
    /// Its destination is inside itself.
    IntoItself,
    /// Its destination is inside something that is leaving.
    DestinationLeaving,
    /// It holds something the user wants to keep.
    ContainsKept,
    /// It holds something that should have left first and could not.
    ContainsBlocked,
    /// Its disk is not connected.
    DiskMissing,
    /// Its path goes through a link, so it is really somewhere else.
    ThroughLink,
    /// Moving it could break something, and SwipeSort cannot check it yet.
    RiskNotChecked,
    /// The folder it came from is now somewhere else.
    OriginMoved,
    /// The operation was cut halfway and the disk does not match either end.
    Unclear,
    /// The disk is full.
    DiskFull,
    /// Another Windows error, with its number.
    System(i32),
}

impl From<Conflict> for Blocked {
    fn from(conflict: Conflict) -> Self {
        match conflict {
            Conflict::Inside(reason) => Self::Protected(reason),
            Conflict::Contains(reason) => Self::ContainsProtected(reason),
        }
    }
}

/// The reasons that need no further detail, with their stable name.
const PLAIN: &[(Blocked, &str)] = &[
    (Blocked::Missing, "missing"),
    (Blocked::Changed, "changed"),
    (Blocked::InUse, "in_use"),
    (Blocked::AccessDenied, "access_denied"),
    (Blocked::Unreadable, "unreadable"),
    (Blocked::NameTaken, "name_taken"),
    (Blocked::AlreadyThere, "already_there"),
    (Blocked::IntoItself, "into_itself"),
    (Blocked::DestinationLeaving, "destination_leaving"),
    (Blocked::ContainsKept, "contains_kept"),
    (Blocked::ContainsBlocked, "contains_blocked"),
    (Blocked::DiskMissing, "disk_missing"),
    (Blocked::ThroughLink, "through_link"),
    (Blocked::RiskNotChecked, "risk_not_checked"),
    (Blocked::OriginMoved, "origin_moved"),
    (Blocked::Unclear, "unclear"),
    (Blocked::DiskFull, "disk_full"),
];

/// The stable form kept in the database, such as `in_use` or `protected:cloud`.
impl fmt::Display for Blocked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protected(reason) => write!(formatter, "protected:{}", reason.as_str()),
            Self::ContainsProtected(reason) => {
                write!(formatter, "contains_protected:{}", reason.as_str())
            }
            Self::System(code) => write!(formatter, "system:{code}"),
            plain => PLAIN
                .iter()
                .find(|(reason, _)| reason == plain)
                .map_or(Err(fmt::Error), |(_, name)| formatter.write_str(name)),
        }
    }
}

impl FromStr for Blocked {
    type Err = UnknownName;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let unknown = || UnknownName {
            kind: "Blocked",
            name: text.to_owned(),
        };
        match text.split_once(':') {
            Some(("protected", reason)) => reason.parse().map(Self::Protected),
            Some(("contains_protected", reason)) => reason.parse().map(Self::ContainsProtected),
            Some(("system", code)) => code.parse().map(Self::System).map_err(|_| unknown()),
            Some(_) => Err(unknown()),
            None => PLAIN
                .iter()
                .find(|(_, name)| *name == text)
                .map(|(reason, _)| *reason)
                .ok_or_else(unknown),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_can_be_stored_and_read_back() {
        let plain = PLAIN.iter().map(|(reason, _)| *reason);
        let detailed = ZoneReason::ALL
            .iter()
            .flat_map(|zone| [Blocked::Protected(*zone), Blocked::ContainsProtected(*zone)]);
        for reason in plain.chain(detailed).chain([Blocked::System(-5)]) {
            assert_eq!(reason.to_string().parse(), Ok(reason));
        }
    }

    #[test]
    fn an_unknown_reason_is_an_error() {
        for text in ["", "nope", "protected:nope", "system:x", "nope:cloud"] {
            assert!(text.parse::<Blocked>().is_err(), "{text:?}");
        }
    }
}
