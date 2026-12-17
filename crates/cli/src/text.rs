//! Everything the user reads, in Spanish.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

use swipesort_domain::{
    Blocked, Contents, Item, ItemKind, ProjectKind, Timestamp, ZoneReason, display_path,
};
use swipesort_scan::ScanError;

use crate::simulation::Simulation;

/// How many entries are listed by name in each section.
const LISTED: usize = 10;
const DAY: i64 = 24 * 60 * 60 * 1_000_000;
const YEAR: i64 = 365 * DAY;

pub(crate) fn report(simulation: &Simulation) -> String {
    let mut text = String::new();
    // Writing to a String does not fail.
    let _ = write_report(&mut text, simulation);
    text
}

fn write_report(out: &mut String, simulation: &Simulation) -> std::fmt::Result {
    let items = &simulation.items;
    let total = items
        .iter()
        .fold(Contents::default(), |total, item| total.and(item.contents));
    let count = |kind: fn(&ItemKind) -> bool| items.iter().filter(|item| kind(&item.kind)).count();

    writeln!(out, "SwipeSort · simulación. No se ha cambiado nada.\n")?;
    writeln!(out, "Carpeta     {}", display_path(&simulation.folder))?;
    writeln!(
        out,
        "Contenido   {}: {}, {}, {} y {}",
        amount(items.len(), "elemento", "elementos"),
        amount(count(|kind| *kind == ItemKind::File), "archivo", "archivos"),
        amount(
            count(|kind| *kind == ItemKind::Folder),
            "carpeta",
            "carpetas"
        ),
        amount(
            count(|kind| matches!(kind, ItemKind::Project(_))),
            "proyecto",
            "proyectos"
        ),
        amount(count(|kind| *kind == ItemKind::Link), "enlace", "enlaces"),
    )?;
    writeln!(
        out,
        "Ocupa       {} en {} y {} por dentro",
        size(total.bytes),
        amount(total.files, "archivo", "archivos"),
        amount(total.folders, "subcarpeta", "subcarpetas"),
    )?;
    if total.unreadable > 0 {
        writeln!(
            out,
            "Sin leer    {} no se han podido leer: las cifras se quedan cortas",
            amount(total.unreadable, "elemento", "elementos")
        )?;
    }

    write_projects(out, items, total.projects)?;
    writeln!(out, "\nLo que más ocupa")?;
    for item in items.iter().take(LISTED) {
        writeln!(
            out,
            "  {:>9}  {:<22}  {}",
            size(item.contents.bytes),
            kind(item.kind),
            name(&item.path)
        )?;
    }
    write_ages(out, items, simulation.at)?;
    write_plan(out, simulation)
}

/// The projects of the folder, and how many more there are inside its folders.
fn write_projects(out: &mut String, items: &[Item], inside: u64) -> std::fmt::Result {
    let mut projects: BTreeMap<&str, (usize, u64)> = BTreeMap::new();
    for item in items {
        if let ItemKind::Project(project) = item.kind {
            let entry = projects.entry(project_name(project)).or_default();
            *entry = (entry.0 + 1, entry.1 + item.contents.bytes);
        }
    }
    if projects.is_empty() && inside == 0 {
        return Ok(());
    }
    writeln!(out, "\nProyectos (cada uno se trata como una sola cosa)")?;
    for (name, (count, bytes)) in projects {
        writeln!(
            out,
            "  {:>5}  {name:<28}  {:>9}",
            number_of(count),
            size(bytes)
        )?;
    }
    if inside > 0 {
        let inside = amount(inside, "proyecto", "proyectos");
        writeln!(out, "  Además, dentro de las carpetas hay {inside}.")?;
    }
    Ok(())
}

/// How long ago the content of each entry last changed.
fn write_ages(out: &mut String, items: &[Item], now: Timestamp) -> std::fmt::Result {
    let ranges = [
        ("menos de 1 mes", 30 * DAY),
        ("de 1 mes a 1 año", YEAR),
        ("de 1 a 5 años", 5 * YEAR),
        ("más de 5 años", i64::MAX),
    ];
    let mut totals = vec![(0usize, 0u64); ranges.len() + 1];
    for item in items {
        let slot = item.contents.newest.map_or(ranges.len(), |newest| {
            let age = now.as_micros().saturating_sub(newest.as_micros());
            ranges
                .iter()
                .position(|(_, limit)| age < *limit)
                .unwrap_or(ranges.len() - 1)
        });
        totals[slot].0 += 1;
        totals[slot].1 += item.contents.bytes;
    }
    writeln!(out, "\nÚltimo cambio dentro de cada elemento")?;
    let names = ranges.iter().map(|(name, _)| *name).chain(["sin archivos"]);
    for (name, (count, bytes)) in names.zip(totals) {
        if count > 0 {
            writeln!(
                out,
                "  {name:<18}  {:>6}  {:>9}",
                number_of(count),
                size(bytes)
            )?;
        }
    }
    Ok(())
}

fn write_plan(out: &mut String, simulation: &Simulation) -> std::fmt::Result {
    let leaving_bytes: u64 = simulation.leaving().map(|item| item.contents.bytes).sum();
    writeln!(out, "\nSi lo apartaras todo a revisión")?;
    writeln!(
        out,
        "  Se podría apartar   {} ({})",
        amount(simulation.leaving().count(), "elemento", "elementos"),
        size(leaving_bytes)
    )?;
    if let Some(folder) = &simulation.review_folder {
        writeln!(out, "  Iría a              {}", display_path(folder))?;
        writeln!(
            out,
            "                      en el mismo disco: no se copia nada y sigue ocupando lo mismo"
        )?;
        writeln!(
            out,
            "  Pasos del diario    {}, {}",
            number_of(simulation.steps),
            amount(simulation.new_folders, "carpeta nueva", "carpetas nuevas")
        )?;
    }
    if simulation.staying.is_empty() {
        return Ok(());
    }

    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for (_, reason) in &simulation.staying {
        *reasons.entry(reason_text(*reason)).or_default() += 1;
    }
    writeln!(
        out,
        "  Se quedaría         {}:",
        amount(simulation.staying.len(), "elemento", "elementos")
    )?;
    let mut reasons: Vec<_> = reasons.into_iter().collect();
    reasons.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| one.0.cmp(&other.0)));
    for (reason, count) in reasons {
        writeln!(out, "    {:>6}  {reason}", number_of(count))?;
    }
    writeln!(out, "\n  Por ejemplo")?;
    for (path, reason) in simulation.staying.iter().take(LISTED) {
        writeln!(out, "    {:<40}  {}", name(path), reason_text(*reason))?;
    }
    Ok(())
}

pub(crate) fn scan_error(error: &ScanError) -> String {
    match error {
        ScanError::Protected { path, reason } => format!(
            "«{}» es una carpeta protegida ({}). SwipeSort no ordena lo que hay dentro.",
            display_path(path),
            zone_text(*reason)
        ),
        ScanError::Read { path, source } => {
            format!("no se puede leer «{}» ({source}).", display_path(path))
        }
        ScanError::Start(_) => "no se ha podido arrancar el escáner.".to_owned(),
    }
}

fn reason_text(reason: Blocked) -> String {
    match reason {
        Blocked::Protected(zone) => format!("protegido: {}", zone_text(zone)),
        Blocked::ContainsProtected(zone) => {
            format!("tiene dentro algo protegido: {}", zone_text(zone))
        }
        Blocked::Missing => "ya no está".to_owned(),
        Blocked::Changed => "ha cambiado desde que se leyó".to_owned(),
        Blocked::InUse => "abierto en otro programa".to_owned(),
        Blocked::AccessDenied => "Windows no deja cambiarlo".to_owned(),
        Blocked::Unreadable => "hay partes que no se pueden leer".to_owned(),
        Blocked::NameTaken => "ya hay algo con ese nombre".to_owned(),
        Blocked::AlreadyThere => "ya está ahí".to_owned(),
        Blocked::IntoItself => "el destino está dentro de sí mismo".to_owned(),
        Blocked::DestinationLeaving => "el destino también se va".to_owned(),
        Blocked::ContainsKept => "tiene dentro algo que quieres conservar".to_owned(),
        Blocked::ContainsBlocked => "tiene dentro algo que no ha podido salir".to_owned(),
        Blocked::DiskMissing => "su disco no está conectado".to_owned(),
        Blocked::ThroughLink => "se llega a él a través de un enlace".to_owned(),
        Blocked::RiskNotChecked => "moverlo podría romper algo".to_owned(),
        Blocked::OriginMoved => "su carpeta de origen se ha movido".to_owned(),
        Blocked::Unclear => "el disco no coincide con lo esperado".to_owned(),
        Blocked::DiskFull => "el disco está lleno".to_owned(),
        Blocked::System(code) => format!("error {code} de Windows"),
    }
}

fn zone_text(reason: ZoneReason) -> &'static str {
    match reason {
        ZoneReason::Windows => "Windows",
        ZoneReason::Programs => "programa instalado",
        ZoneReason::ProgramData => "datos de programas",
        ZoneReason::ProgramDocuments => "carpeta de un programa",
        ZoneReason::Cloud => "sincronizado con la nube",
        ZoneReason::UserFolder => "carpeta principal de Windows",
        ZoneReason::DiskSystem => "sistema del disco",
        ZoneReason::Review => "ya apartado por SwipeSort",
        ZoneReason::UserChoice => "lo has protegido tú",
    }
}

fn kind(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::File => "archivo",
        ItemKind::Folder => "carpeta",
        ItemKind::Link => "enlace",
        ItemKind::Project(project) => project_name(project),
    }
}

fn project_name(project: ProjectKind) -> &'static str {
    match project {
        ProjectKind::Git => "repositorio git",
        ProjectKind::GitWorktree => "copia de trabajo de git",
        ProjectKind::PythonEnvironment => "entorno de Python",
        ProjectKind::Reaper => "proyecto de REAPER",
        ProjectKind::Music => "proyecto de música",
        ProjectKind::Game => "proyecto de juego",
        ProjectKind::Media => "proyecto de vídeo o foto",
        ProjectKind::Code => "código",
        ProjectKind::PortableProgram => "programa portátil",
    }
}

fn name(path: &Path) -> String {
    path.file_name().map_or_else(
        || display_path(path),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// `1 archivo`, `1.234 archivos`.
fn amount(count: impl TryInto<u64>, one: &str, many: &str) -> String {
    let count = count.try_into().unwrap_or(u64::MAX);
    format!("{} {}", number(count), if count == 1 { one } else { many })
}

fn number_of(count: usize) -> String {
    number(u64::try_from(count).unwrap_or(u64::MAX))
}

/// With a dot every three digits, as it is written in Spain.
fn number(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    grouped
}

/// Like the Windows Explorer: units of 1024 and three figures.
fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "it is only shown with three figures"
    )]
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    // Three figures: 1,23 · 12,3 · 123.
    let decimals = if value < 10.0 {
        2
    } else {
        usize::from(value < 100.0)
    };
    format!("{value:.decimals$} {}", UNITS[unit]).replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_in_spain() {
        assert_eq!(number(7), "7");
        assert_eq!(number(1234), "1.234");
        assert_eq!(number(1_234_567), "1.234.567");
        assert_eq!(amount(1u64, "archivo", "archivos"), "1 archivo");
        assert_eq!(amount(0u64, "archivo", "archivos"), "0 archivos");
    }

    #[test]
    fn sizes_are_written_as_the_explorer_does() {
        assert_eq!(size(512), "512 bytes");
        assert_eq!(size(1536), "1,50 KB");
        assert_eq!(size(15 * 1024 * 1024), "15,0 MB");
        assert_eq!(size(150 * 1024 * 1024 * 1024), "150 GB");
    }

    #[test]
    fn every_reason_has_its_own_words() {
        let reasons = [Blocked::InUse, Blocked::Missing, Blocked::System(5)];
        let texts: Vec<_> = reasons.into_iter().map(reason_text).collect();
        assert_eq!(
            texts,
            [
                "abierto en otro programa",
                "ya no está",
                "error 5 de Windows"
            ]
        );
    }
}
