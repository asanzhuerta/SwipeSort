<p align="center">
  <img src="branding/logo.svg" alt="" width="112">
</p>

<h1 align="center">SwipeSort</h1>

<p align="center">
  <strong>Sort your drive as if it were Tinder.</strong><br>
  One card at a time: keep it, move it or set it aside, with the arrow keys.
</p>

<p align="center">
  <img alt="Status: in development" src="https://img.shields.io/badge/status-in_development-3ddbb0">
  <a href="LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-1d1a16"></a>
  <a href="README.es.md"><img alt="Léelo en español" src="https://img.shields.io/badge/le%C3%A9lo_en-espa%C3%B1ol-1d1a16"></a>
</p>

<p align="center">
  <img src="docs/capturas/carta-en.webp" alt="Mock-up: a card with a photo, its size and date, a note saying it is the only copy, and the folder it would move to" width="880">
</p>

> [!NOTE]
> Version 0.1 is out: it sorts a folder card by card and only moves what carries no risk.
> Repairing links comes later, and the pictures show a mock-up with invented files.

## What it will do

- **Go through a messy folder card by card,** with a real preview and the context you need to
  decide: where it came from, what uses it, and whether you could get it back.
- **Build a folder structure that makes sense,** by topic, learning from what you decide.
- **Warn you before something breaks.** Moving an audio file can break a REAPER project, and
  moving a folder can break a shortcut, a Python environment or a git worktree. SwipeSort finds
  those links, repairs the ones it can verify and blocks the rest, telling you why.
- **Never delete behind your back.** What you discard waits in a review folder, then goes to the
  Recycle Bin, and you confirm both steps. Any decision can be undone until then.
- **Stay on your computer.** No account, no telemetry, no uploads.

| ← | ↓ | ↑ | → |
|:---:|:---:|:---:|:---:|
| Out | Later | Move | Keep |

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/capturas/duplicado-en.webp" alt="Mock-up: two identical PDF files side by side, labelled A and B">
      <strong>Duplicates, side by side.</strong> Compared by content, not by name.
    </td>
    <td width="50%" valign="top">
      <img src="docs/capturas/proyecto-en.webp" alt="Mock-up: a REAPER project that cannot be moved, with the reason">
      <strong>A project is one card,</strong> and it is blocked when moving it would break it.
    </td>
  </tr>
</table>

## Download

Get the portable `.exe` from the [latest release](https://github.com/asanzhuerta/SwipeSort/releases/latest).
It needs no installation on Windows 11 and keeps its data in a `datos` folder next to it.

It is not digitally signed yet, so Windows may warn the first time you open it: under **More
info** there is **Run anyway**. To check the download, compare its hash with the `.sha256` file
of the release:

```powershell
Get-FileHash .\SwipeSort-*-portable.exe -Algorithm SHA256
```

## Try the mock-up

**[Open it in your browser](https://asanzhuerta.netlify.app/projects/swipesort/maqueta.html?lang=en)**.
It works with the arrow keys, the mouse or a finger, and it touches no files. Its source is in
[`docs/maqueta`](docs/maqueta/index.html), and opinions are welcome as
[issues](https://github.com/asanzhuerta/SwipeSort/issues).

## Where it is going

The first version, for Windows 11, focuses on emptying a Downloads folder comfortably. Repairing
links comes next and Android later. See the [plan](PLANNING.md) and the
[documentation](docs/), both in Spanish.

Built with Rust, [Tauri 2](https://tauri.app), Svelte 5 and SQLite.

## Contributing

Ideas and opinions are welcome in [Issues](https://github.com/asanzhuerta/SwipeSort/issues). Code
guidelines are in [CONTRIBUTING.md](CONTRIBUTING.md). Please never attach real scans, paths or
file names.

## Licence

[MIT](LICENSE)
