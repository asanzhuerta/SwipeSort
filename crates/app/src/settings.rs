//! The settings, kept in a commented `config.toml` that can be edited by hand
//! (RF-110). A value that is not valid never stops the program: it is reported
//! and the factory one is used instead.

use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use swipesort_domain::RelativePath;
use toml::{Table, Value};
use ts_rs::TS;

/// Name of the file, in the data folder.
pub const FILE_NAME: &str = "config.toml";

/// Everything the user can change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    /// `es`, `en`, or `auto` for the language of Windows (RF-100).
    pub language: Language,
    /// How many decisions make a batch (RF-04).
    pub batch_size: u32,
    /// Where the folders of each theme are. `None`: the Documents folder.
    #[ts(type = "string | null")]
    pub destination_root: Option<PathBuf>,
    /// Folders that SwipeSort never touches, besides those of the system (RF-21).
    #[ts(type = "Array<string>")]
    pub protected: Vec<PathBuf>,
    /// The key of each action (RF-03), as the browser names them.
    pub keys: Keys,
    /// The folder of each theme, inside `destination_root` (RF-40).
    pub themes: Themes,
}

/// The language of the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Language {
    /// The one Windows uses, if it is Spanish or English.
    Auto,
    /// Español.
    Es,
    /// English.
    En,
}

/// The keys of the deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
#[allow(missing_docs, reason = "each one is the action of the same name")]
pub struct Keys {
    pub keep: String,
    pub out: String,
    #[serde(rename = "move")]
    pub move_: String,
    pub later: String,
    pub choose: String,
    pub undo: String,
    pub info: String,
    pub open: String,
    pub explorer: String,
    pub enter: String,
    pub play: String,
    pub rename: String,
}

/// Where each kind of thing goes, counting from `destination_root`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
#[allow(missing_docs, reason = "each one is the theme of the same name")]
pub struct Themes {
    pub screenshots: String,
    pub photos: String,
    pub documents: String,
    pub recordings: String,
    pub tabs: String,
    pub music_projects: String,
    pub projects: String,
    pub portable: String,
}

/// A value of `config.toml` that was not valid and has been replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Warning {
    /// Where it is, such as `keys.undo`.
    pub key: String,
    /// What was written.
    pub found: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Auto,
            batch_size: 100,
            destination_root: None,
            protected: Vec::new(),
            keys: Keys::default(),
            themes: Themes::default(),
        }
    }
}

impl Default for Keys {
    fn default() -> Self {
        let key = str::to_owned;
        Self {
            keep: key("ArrowRight"),
            out: key("ArrowLeft"),
            move_: key("ArrowUp"),
            later: key("ArrowDown"),
            choose: key("m"),
            undo: key("z"),
            info: key("i"),
            open: key("o"),
            explorer: key("e"),
            enter: key("Enter"),
            play: key(" "),
            rename: key("r"),
        }
    }
}

impl Default for Themes {
    fn default() -> Self {
        let folder = str::to_owned;
        Self {
            screenshots: folder(r"Personal\Capturas"),
            photos: folder(r"Personal\Fotos y vídeos"),
            documents: folder(r"Personal\Documentos"),
            recordings: folder(r"Música\Grabaciones"),
            tabs: folder(r"Música\Tablaturas"),
            music_projects: folder(r"Música\Proyectos"),
            projects: folder("Proyectos"),
            portable: folder("Programas portables"),
        }
    }
}

const BATCH_SIZES: std::ops::RangeInclusive<u32> = 10..=1000;

impl Keys {
    fn pairs(&self) -> [(&'static str, &String); 12] {
        [
            ("keep", &self.keep),
            ("out", &self.out),
            ("move", &self.move_),
            ("later", &self.later),
            ("choose", &self.choose),
            ("undo", &self.undo),
            ("info", &self.info),
            ("open", &self.open),
            ("explorer", &self.explorer),
            ("enter", &self.enter),
            ("play", &self.play),
            ("rename", &self.rename),
        ]
    }

    fn slot(&mut self, name: &str) -> Option<&mut String> {
        Some(match name {
            "keep" => &mut self.keep,
            "out" => &mut self.out,
            "move" => &mut self.move_,
            "later" => &mut self.later,
            "choose" => &mut self.choose,
            "undo" => &mut self.undo,
            "info" => &mut self.info,
            "open" => &mut self.open,
            "explorer" => &mut self.explorer,
            "enter" => &mut self.enter,
            "play" => &mut self.play,
            "rename" => &mut self.rename,
            _ => return None,
        })
    }

    /// Whether two actions share a key, which would make one of them unreachable.
    fn has_repeated(&self) -> bool {
        let keys: Vec<String> = self
            .pairs()
            .iter()
            .map(|(_, key)| key.to_lowercase())
            .collect();
        keys.iter()
            .enumerate()
            .any(|(position, key)| keys[..position].contains(key))
    }
}

impl Themes {
    fn pairs(&self) -> [(&'static str, &String); 8] {
        [
            ("screenshots", &self.screenshots),
            ("photos", &self.photos),
            ("documents", &self.documents),
            ("recordings", &self.recordings),
            ("tabs", &self.tabs),
            ("music_projects", &self.music_projects),
            ("projects", &self.projects),
            ("portable", &self.portable),
        ]
    }

    /// The folder of each theme, in the order of the keys of the picker.
    pub(crate) fn folders(&self) -> [&String; 8] {
        self.pairs().map(|(_, folder)| folder)
    }

    fn slot(&mut self, name: &str) -> Option<&mut String> {
        Some(match name {
            "screenshots" => &mut self.screenshots,
            "photos" => &mut self.photos,
            "documents" => &mut self.documents,
            "recordings" => &mut self.recordings,
            "tabs" => &mut self.tabs,
            "music_projects" => &mut self.music_projects,
            "projects" => &mut self.projects,
            "portable" => &mut self.portable,
            _ => return None,
        })
    }
}

impl Settings {
    /// Reads the settings of the data folder. If there is no file, the factory
    /// settings are used and nothing is reported.
    pub fn load(data: &Path) -> (Self, Vec<Warning>) {
        match std::fs::read_to_string(data.join(FILE_NAME)) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (Self::default(), Vec::new()),
            Err(error) => (
                Self::default(),
                vec![Warning {
                    key: FILE_NAME.to_owned(),
                    found: error.to_string(),
                }],
            ),
        }
    }

    /// Reads the text of a `config.toml`, value by value.
    pub fn parse(text: &str) -> (Self, Vec<Warning>) {
        let mut settings = Self::default();
        let mut warnings = Vec::new();
        let table = match text.parse::<Table>() {
            Ok(table) => table,
            Err(error) => {
                warnings.push(Warning {
                    key: FILE_NAME.to_owned(),
                    found: error.message().to_owned(),
                });
                return (settings, warnings);
            }
        };
        let mut reject = |key: &str, value: &Value| {
            warnings.push(Warning {
                key: key.to_owned(),
                found: value.to_string(),
            });
        };

        for (key, value) in &table {
            let accepted = match key.as_str() {
                "language" => value
                    .as_str()
                    .and_then(parse_language)
                    .map(|language| settings.language = language)
                    .is_some(),
                "batch_size" => value
                    .as_integer()
                    .and_then(|size| u32::try_from(size).ok())
                    .filter(|size| BATCH_SIZES.contains(size))
                    .map(|size| settings.batch_size = size)
                    .is_some(),
                "destination_root" => match value.as_str() {
                    Some("") => true,
                    Some(text) if Path::new(text).is_absolute() => {
                        settings.destination_root = Some(PathBuf::from(text));
                        true
                    }
                    _ => false,
                },
                "protected" => value
                    .as_array()
                    .and_then(|folders| absolute_paths(folders))
                    .map(|folders| settings.protected = folders)
                    .is_some(),
                "keys" | "destinations" => {
                    let Some(entries) = value.as_table() else {
                        reject(key, value);
                        continue;
                    };
                    for (name, value) in entries {
                        let full = format!("{key}.{name}");
                        let slot = if key == "keys" {
                            settings.keys.slot(name)
                        } else {
                            settings.themes.slot(name)
                        };
                        let text = value.as_str().filter(|text| is_valid(key, text));
                        match (slot, text) {
                            (Some(slot), Some(text)) => text.clone_into(slot),
                            _ => reject(&full, value),
                        }
                    }
                    true
                }
                _ => false,
            };
            if !accepted {
                reject(key, value);
            }
        }
        if settings.keys.has_repeated() {
            warnings.push(Warning {
                key: "keys".to_owned(),
                found: "repeated".to_owned(),
            });
            settings.keys = Keys::default();
        }
        (settings, warnings)
    }

    /// Writes the settings with their explanations, in the given language.
    #[allow(
        clippy::disallowed_methods,
        reason = "it is the file of SwipeSort, in its own data folder"
    )]
    pub fn save(&self, data: &Path, spanish: bool) -> io::Result<()> {
        std::fs::create_dir_all(data)?;
        let draft = data.join(format!("{FILE_NAME}.nuevo"));
        std::fs::write(&draft, self.render(spanish))?;
        std::fs::rename(draft, data.join(FILE_NAME))
    }

    /// The text of `config.toml`.
    pub fn render(&self, spanish: bool) -> String {
        let say = |es: &'static str, en: &'static str| if spanish { es } else { en };
        let quoted = |text: &str| Value::from(text).to_string();
        let mut text = String::new();
        let mut line = |content: String| {
            text.push_str(&content);
            text.push('\n');
        };
        line(say(
            "# Ajustes de SwipeSort. Se pueden cambiar aquí con el programa cerrado.\n# Si un valor no es válido, SwipeSort avisa y usa el de fábrica.\n",
            "# SwipeSort settings. They can be changed here while the program is closed.\n# If a value is not valid, SwipeSort says so and uses the factory one.\n",
        ).to_owned());
        line(
            say(
                "# Idioma: \"es\", \"en\" o \"auto\" (el de Windows).",
                "# Language: \"es\", \"en\" or \"auto\" (the one of Windows).",
            )
            .to_owned(),
        );
        line(format!(
            "language = {}\n",
            quoted(language_name(self.language))
        ));
        line(
            say(
                "# Cuántas decisiones forman un lote, entre 10 y 1000.",
                "# How many decisions make a batch, between 10 and 1000.",
            )
            .to_owned(),
        );
        line(format!("batch_size = {}\n", self.batch_size));
        line(
            say(
                "# Dónde están las carpetas de cada tema. Vacío: Documentos.",
                "# Where the folders of each theme are. Empty: Documents.",
            )
            .to_owned(),
        );
        let root = self
            .destination_root
            .as_deref()
            .map(|root| root.to_string_lossy().into_owned())
            .unwrap_or_default();
        line(format!("destination_root = {}\n", quoted(&root)));
        line(
            say(
                "# Carpetas que SwipeSort no toca nunca, además de las del sistema.",
                "# Folders SwipeSort never touches, besides those of the system.",
            )
            .to_owned(),
        );
        let folders: Vec<String> = self
            .protected
            .iter()
            .map(|folder| quoted(&folder.to_string_lossy()))
            .collect();
        line(format!("protected = [{}]\n", folders.join(", ")));
        line(say(
            "# Tecla de cada acción, con los nombres del navegador: \"ArrowLeft\", \"z\", \" \" (espacio)...",
            "# Key of each action, with the names of the browser: \"ArrowLeft\", \"z\", \" \" (space)...",
        ).to_owned());
        line("[keys]".to_owned());
        for (name, key) in self.keys.pairs() {
            line(format!("{name} = {}", quoted(key)));
        }
        line(String::new());
        line(say(
            "# Carpeta de cada tema, dentro de destination_root. A las fotos se les añade el año.",
            "# Folder of each theme, inside destination_root. Photos get the year added.",
        ).to_owned());
        line("[destinations]".to_owned());
        for (name, folder) in self.themes.pairs() {
            line(format!("{name} = {}", quoted(folder)));
        }
        text
    }

    /// Checks settings that come from the settings screen.
    pub fn validate(&self) -> Result<(), Warning> {
        let invalid = |key: &str, found: String| {
            Err(Warning {
                key: key.to_owned(),
                found,
            })
        };
        if !BATCH_SIZES.contains(&self.batch_size) {
            return invalid("batch_size", self.batch_size.to_string());
        }
        if self.keys.has_repeated() {
            return invalid("keys", "repeated".to_owned());
        }
        for (name, key) in self.keys.pairs() {
            if key.is_empty() {
                return invalid(&format!("keys.{name}"), String::new());
            }
        }
        for (name, folder) in self.themes.pairs() {
            if !is_valid("destinations", folder) {
                return invalid(&format!("destinations.{name}"), folder.clone());
            }
        }
        let relative = self.destination_root.iter().chain(&self.protected);
        if let Some(folder) = relative.into_iter().find(|folder| !folder.is_absolute()) {
            return invalid("protected", folder.to_string_lossy().into_owned());
        }
        Ok(())
    }
}

fn parse_language(text: &str) -> Option<Language> {
    match text {
        "auto" => Some(Language::Auto),
        "es" => Some(Language::Es),
        "en" => Some(Language::En),
        _ => None,
    }
}

const fn language_name(language: Language) -> &'static str {
    match language {
        Language::Auto => "auto",
        Language::Es => "es",
        Language::En => "en",
    }
}

fn absolute_paths(values: &[Value]) -> Option<Vec<PathBuf>> {
    values
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        })
        .collect()
}

fn is_valid(table: &str, text: &str) -> bool {
    match table {
        "keys" => !text.is_empty(),
        _ => RelativePath::new(text).is_ok(),
    }
}

/// Writes the list of warnings as a person would read it, for the log.
pub fn describe(warnings: &[Warning]) -> String {
    let mut text = String::new();
    for warning in warnings {
        let _ = writeln!(text, "{}: {}", warning.key, warning.found);
    }
    text
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use super::*;

    #[test]
    fn what_is_written_is_read_back_the_same() {
        let settings = Settings {
            language: Language::Es,
            batch_size: 50,
            destination_root: Some(PathBuf::from(r"D:\Ordenado")),
            protected: vec![PathBuf::from(r"C:\Users\Example\Música\No tocar")],
            keys: Keys {
                undo: "Backspace".to_owned(),
                ..Keys::default()
            },
            themes: Themes {
                tabs: r"Guitarra\Tabs".to_owned(),
                ..Themes::default()
            },
        };
        for spanish in [true, false] {
            let (read, warnings) = Settings::parse(&settings.render(spanish));
            assert_eq!(warnings, []);
            assert_eq!(read, settings);
        }
    }

    #[test]
    fn a_wrong_value_is_reported_and_the_rest_is_kept() {
        let text = "language = \"fr\"\nbatch_size = 50\nunknown = 1\n[keys]\nundo = \"\"\nkeep = \"k\"\n[destinations]\ntabs = '..\\fuera'\n";
        let (settings, warnings) = Settings::parse(text);
        assert_eq!(settings.language, Language::Auto);
        assert_eq!(settings.batch_size, 50);
        assert_eq!(settings.keys.keep, "k");
        assert_eq!(settings.keys.undo, "z");
        assert_eq!(settings.themes.tabs, Themes::default().tabs);
        let keys: Vec<_> = warnings
            .iter()
            .map(|warning| warning.key.as_str())
            .collect();
        assert_eq!(
            keys,
            ["language", "unknown", "keys.undo", "destinations.tabs"]
        );
    }

    #[test]
    fn two_actions_cannot_share_a_key() {
        let (settings, warnings) = Settings::parse("[keys]\nkeep = \"z\"\n");
        assert_eq!(settings.keys, Keys::default());
        assert_eq!(warnings[0].key, "keys");
    }

    #[test]
    fn a_broken_file_does_not_stop_the_program() {
        let (settings, warnings) = Settings::parse("language = \n[[[");
        assert_eq!(settings, Settings::default());
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn the_factory_settings_are_valid() {
        assert_eq!(Settings::default().validate(), Ok(()));
        let (_, warnings) = Settings::parse(&Settings::default().render(true));
        assert_eq!(warnings, []);
    }
}
