//! The words of the files that SwipeSort writes for the user: the history in CSV
//! and the list of what could not be moved. The window has its own words.

use swipesort_domain::{Blocked, ZoneReason};

/// The language of an exported file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tongue {
    Spanish,
    English,
}

impl Tongue {
    pub(crate) const fn of(spanish: bool) -> Self {
        if spanish {
            Self::Spanish
        } else {
            Self::English
        }
    }

    const fn pick(self, spanish: &'static str, english: &'static str) -> &'static str {
        match self {
            Self::Spanish => spanish,
            Self::English => english,
        }
    }

    /// Excel in Spanish splits columns by semicolons; in English, by commas.
    pub(crate) const fn separator(self) -> char {
        match self {
            Self::Spanish => ';',
            Self::English => ',',
        }
    }

    pub(crate) const fn word(self, word: Word) -> &'static str {
        match word {
            Word::Date => self.pick("Fecha", "Date"),
            Word::Decision => self.pick("Decisión", "Decision"),
            Word::Source => self.pick("Origen", "Source"),
            Word::Destination => self.pick("Destino", "Destination"),
            Word::Result => self.pick("Resultado", "Result"),
            Word::Reason => self.pick("Motivo", "Reason"),
            Word::Keep => self.pick("Se queda", "Keep"),
            Word::Out => self.pick("Fuera", "Out"),
            Word::Move => self.pick("Mover", "Move"),
            Word::Later => self.pick("Luego", "Later"),
            Word::Withdrawn => self.pick("Retirada", "Taken back"),
            Word::Pending => self.pick("Pendiente", "Pending"),
            Word::Applied => self.pick("Hecho", "Done"),
            Word::Failed => self.pick("No se pudo", "Could not be done"),
            Word::Undone => self.pick("Deshecho", "Undone"),
            Word::Trashed => self.pick("En la Papelera", "In the Recycle Bin"),
            Word::NothingToDo => self.pick("Nada que hacer", "Nothing to do"),
            Word::CouldNotMove => self.pick(
                "SwipeSort · No se pudieron mover",
                "SwipeSort · Could not be moved",
            ),
            Word::WhatToDo => self.pick("Qué se puede hacer", "What can be done"),
        }
    }

    /// Why something could not be done, as a person would say it.
    pub(crate) fn reason(self, reason: Blocked) -> String {
        let text = match reason {
            Blocked::Protected(zone) => {
                return format!(
                    "{}: {}",
                    self.pick("protegido", "protected"),
                    self.zone(zone)
                );
            }
            Blocked::ContainsProtected(zone) => {
                return format!(
                    "{}: {}",
                    self.pick("tiene dentro algo protegido", "holds something protected"),
                    self.zone(zone)
                );
            }
            Blocked::System(code) => {
                return match self {
                    Self::Spanish => format!("error {code} de Windows"),
                    Self::English => format!("Windows error {code}"),
                };
            }
            Blocked::Missing => self.pick("ya no está", "it is no longer there"),
            Blocked::Changed => self.pick(
                "ha cambiado desde que se decidió",
                "it changed after the decision",
            ),
            Blocked::InUse => self.pick("abierto en otro programa", "open in another program"),
            Blocked::AccessDenied => {
                self.pick("Windows no deja cambiarlo", "Windows does not allow it")
            }
            Blocked::Unreadable => self.pick(
                "hay partes que no se pueden leer",
                "parts of it cannot be read",
            ),
            Blocked::NameTaken => self.pick(
                "ya hay algo con ese nombre",
                "something has that name already",
            ),
            Blocked::AlreadyThere => self.pick("ya está ahí", "it is already there"),
            Blocked::IntoItself => self.pick(
                "el destino está dentro de sí mismo",
                "the destination is inside it",
            ),
            Blocked::DestinationLeaving => {
                self.pick("el destino también se va", "the destination is leaving too")
            }
            Blocked::ContainsKept => self.pick(
                "tiene dentro algo que quieres conservar",
                "it holds something you want to keep",
            ),
            Blocked::ContainsBlocked => self.pick(
                "tiene dentro algo que no ha podido salir",
                "it holds something that could not leave",
            ),
            Blocked::DiskMissing => {
                self.pick("su disco no está conectado", "its disk is not connected")
            }
            Blocked::ThroughLink => self.pick(
                "se llega a él a través de un enlace",
                "it is reached through a link",
            ),
            Blocked::RiskNotChecked => self.pick(
                "moverlo podría romper algo",
                "moving it could break something",
            ),
            Blocked::OriginMoved => {
                self.pick("su carpeta de origen se ha movido", "its folder has moved")
            }
            Blocked::Unclear => self.pick(
                "el disco no coincide con lo esperado",
                "the disk is not as expected",
            ),
            Blocked::DiskFull => self.pick("el disco está lleno", "the disk is full"),
        };
        text.to_owned()
    }

    /// What the user can do about it.
    pub(crate) fn advice(self, reason: Blocked) -> &'static str {
        match reason {
            Blocked::InUse => self.pick(
                "Cierra el programa que lo usa y vuelve a decidir.",
                "Close the program that uses it and decide again.",
            ),
            Blocked::Changed => self.pick(
                "Vuelve a verlo en la baraja: puede que ya no quieras lo mismo.",
                "See it again in the deck: you may not want the same.",
            ),
            Blocked::NameTaken | Blocked::AlreadyThere => self.pick(
                "Elige otro destino o compara los dos.",
                "Choose another destination or compare both.",
            ),
            Blocked::DiskMissing => self.pick(
                "Conecta el disco y vuelve a intentarlo.",
                "Connect the disk and try again.",
            ),
            Blocked::DiskFull => self.pick(
                "Libera espacio en ese disco.",
                "Free some space on that disk.",
            ),
            Blocked::ContainsKept | Blocked::ContainsBlocked | Blocked::ContainsProtected(_) => {
                self.pick(
                    "Entra en la carpeta y decide por dentro.",
                    "Enter the folder and decide inside it.",
                )
            }
            Blocked::AccessDenied => self.pick(
                "Comprueba sus permisos en el Explorador.",
                "Check its permissions in the Explorer.",
            ),
            _ => self.pick("Se queda donde estaba.", "It stays where it was."),
        }
    }

    const fn zone(self, zone: ZoneReason) -> &'static str {
        match zone {
            ZoneReason::Windows => "Windows",
            ZoneReason::Programs => self.pick("programas instalados", "installed programs"),
            ZoneReason::ProgramData => self.pick("datos de programas", "program data"),
            ZoneReason::ProgramDocuments => self.pick(
                "carpeta de un programa en Documentos",
                "a program's folder in Documents",
            ),
            ZoneReason::Cloud => {
                self.pick("sincronizado con la nube", "synchronised with the cloud")
            }
            ZoneReason::UserFolder => self.pick("carpeta principal", "main folder"),
            ZoneReason::DiskSystem => self.pick("sistema del disco", "disk system"),
            ZoneReason::Review => self.pick("carpeta de revisión", "review folder"),
            ZoneReason::UserChoice => self.pick("lo protegiste tú", "protected by you"),
        }
    }
}

/// The fixed words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Word {
    Date,
    Decision,
    Source,
    Destination,
    Result,
    Reason,
    Keep,
    Out,
    Move,
    Later,
    Withdrawn,
    Pending,
    Applied,
    Failed,
    Undone,
    Trashed,
    NothingToDo,
    CouldNotMove,
    WhatToDo,
}

/// A row of a CSV file, with every field quoted.
pub(crate) fn csv_row(fields: &[&str], separator: char) -> String {
    let quoted: Vec<String> = fields
        .iter()
        .map(|field| format!("\"{}\"", field.replace('"', "\"\"")))
        .collect();
    let mut row = quoted.join(&separator.to_string());
    row.push_str("\r\n");
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_fields_keep_their_quotes_and_separators() {
        assert_eq!(
            csv_row(&["a", "b;c", "say \"hi\""], ';'),
            "\"a\";\"b;c\";\"say \"\"hi\"\"\"\r\n"
        );
    }

    #[test]
    fn every_reason_has_words_in_both_languages() {
        for reason in [
            Blocked::InUse,
            Blocked::Protected(ZoneReason::Cloud),
            Blocked::System(5),
        ] {
            for tongue in [Tongue::Spanish, Tongue::English] {
                assert_ne!(tongue.reason(reason), "");
                assert_ne!(tongue.advice(reason), "");
            }
        }
        assert_eq!(
            Tongue::Spanish.reason(Blocked::System(5)),
            "error 5 de Windows"
        );
    }
}
