//! Simulates sorting a folder. It reads the disk and tells what SwipeSort would
//! see and what it could do, without changing anything: it has no way to.

#![cfg(windows)]

mod simulation;
mod text;

use std::path::PathBuf;
use std::process::ExitCode;

use swipesort_domain::{ProtectedZones, Reach, Zone, ZoneReason};
use swipesort_ops::MountedVolumes;
use swipesort_scan::canonical;

use crate::simulation::Simulation;

const HELP: &str = "\
SwipeSort · simulación

Lee una carpeta y cuenta lo que SwipeSort vería en ella y lo que podría hacer.
No cambia nada: no mueve, no crea y no borra.

Uso:
  swipesort-cli simular <carpeta> [--proteger <carpeta>]...

  --proteger <carpeta>   Trata esa carpeta como intocable. Se puede repetir.
";

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let request = match Request::read(arguments) {
        Ok(Some(request)) => request,
        Ok(None) => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Err(problem) => {
            eprintln!("{problem}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    match request.run() {
        Ok(report) => {
            print!("{report}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("No se ha podido simular: {problem}");
            ExitCode::FAILURE
        }
    }
}

/// What the user asked for.
struct Request {
    folder: PathBuf,
    protected: Vec<PathBuf>,
}

impl Request {
    /// `None` if they asked for help.
    fn read(arguments: Vec<std::ffi::OsString>) -> Result<Option<Self>, String> {
        let mut arguments = arguments.into_iter();
        match arguments.next() {
            None => return Ok(None),
            Some(command) if matches!(command.to_str(), Some("--ayuda" | "-h" | "--help")) => {
                return Ok(None);
            }
            Some(command) if command == "simular" => {}
            Some(command) => {
                return Err(format!(
                    "No conozco la orden «{}».",
                    command.to_string_lossy()
                ));
            }
        }

        let mut folder = None;
        let mut protected = Vec::new();
        while let Some(argument) = arguments.next() {
            if argument == "--proteger" {
                let path = arguments
                    .next()
                    .ok_or("Falta la carpeta después de --proteger.")?;
                protected.push(PathBuf::from(path));
            } else if folder.is_none() {
                folder = Some(PathBuf::from(argument));
            } else {
                return Err("Solo se puede simular una carpeta cada vez.".to_owned());
            }
        }
        let folder = folder.ok_or("Falta la carpeta que simular.")?;
        Ok(Some(Self { folder, protected }))
    }

    fn run(&self) -> Result<String, String> {
        let volumes = swipesort_windows::volumes()
            .map_err(|error| format!("no se pueden leer los discos ({error})"))?;
        let mut zones = ProtectedZones::new(swipesort_windows::system_zones(&volumes));
        for folder in &self.protected {
            let folder = canonical(folder).map_err(|error| text::scan_error(&error))?;
            zones.protect(Zone::new(
                &folder,
                Reach::Everything,
                ZoneReason::UserChoice,
            ));
        }
        let mounted =
            MountedVolumes::new(volumes.into_iter().map(|volume| (volume.id, volume.root)));
        let folder = canonical(&self.folder).map_err(|error| text::scan_error(&error))?;
        let simulation = Simulation::run(&folder, zones, &mounted)?;
        Ok(text::report(&simulation))
    }
}
