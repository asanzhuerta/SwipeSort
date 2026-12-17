use thiserror::Error;

/// A stored name that this version of SwipeSort does not recognise.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown {kind} \"{name}\"")]
pub struct UnknownName {
    /// Which type was being read.
    pub kind: &'static str,
    /// What was found instead.
    pub name: String,
}

/// Declares an enum whose variants have a stable name, the one kept in the
/// database. Renaming a variant in the code never changes what is stored.
macro_rules! text_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($(#[$variant_meta:meta])* $variant:ident => $text:literal,)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        $vis enum $name {
            $($(#[$variant_meta])* $variant,)+
        }

        impl $name {
            /// Every value, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// The stable name kept in the database.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }
        }

        impl std::str::FromStr for $name {
            type Err = $crate::text_enum::UnknownName;

            fn from_str(name: &str) -> Result<Self, Self::Err> {
                match name {
                    $($text => Ok(Self::$variant),)+
                    _ => Err($crate::text_enum::UnknownName {
                        kind: stringify!($name),
                        name: name.to_owned(),
                    }),
                }
            }
        }
    };
}

pub(crate) use text_enum;
