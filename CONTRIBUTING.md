# Contributing

SwipeSort moves and discards people's files, so the bar is correctness first, clarity second and
speed third, and it aims for all three. Read [`docs/`](docs/) before a large change; the
specification and the architecture are in Spanish.

## Ground rules

1. **Never lose data.** Every change to the disk goes through `swipesort-ops`: plan, journal,
   execute, verify. No other crate calls a mutating file-system function: `clippy.toml`
   disallows them everywhere, and only the real `Disk` of `swipesort-ops` and test code may
   allow them, with a reason.
2. **No personal data in the repository.** No real paths, file names, scans, databases or
   exports, not even in tests or screenshots. Generate fixtures. `scripts/check-privacy.sh`
   runs in CI.
3. **One change, one purpose.** Small commits with an imperative subject that says what changes.
   Refactors travel apart from behaviour.

## Rust

- **Layers.** `domain` has no I/O and depends on no other crate. Dependencies point towards it.
- **Make invalid states unrepresentable.** Enums over flags, newtypes over bare integers and
  strings (`ItemId`, `VolumeId`, `ByteSize`). Parse at the edge, trust inside.
- **Errors are values.** One `thiserror` enum per crate with the context needed to act on it.
  `unwrap`, `expect` and `panic!` are for tests and for invariants proven on the spot.
- **`unsafe` lives in one place.** Windows calls sit behind small safe wrappers in
  `swipesort-windows`, each block with a `// SAFETY:` comment. The workspace forbids
  `unsafe_code` everywhere else.
- **Paths are `Path`/`OsStr`,** never `String`. Windows names are not always valid Unicode, and
  paths can exceed 260 characters.
- **Functions do one thing** and read top-down. Prefer a name over a comment; comment the *why*.
- **No speculative abstraction.** A trait needs two real implementations, the test double included.
- **Measure before optimising.** Performance changes come with a benchmark, before and after.

Required to merge:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Tauri and Svelte

The window needs Node 24 and pnpm 10 besides Rust. From `desktop/`:

```bash
pnpm install
pnpm tauri dev                 # the app, reloading as you edit
pnpm tauri build --no-bundle   # the portable program, in target/release
```

`SWIPESORT_DATA` points the app to another data folder, so that a test never touches your own
decisions. Try the window on invented folders, never on real ones.

Required to merge, also from `desktop/`:

```bash
pnpm lint
pnpm check
pnpm test
```

The Rust tests write the TypeScript types of `src/lib/bindings`; commit them with the change.

- Commands are thin: deserialise, call one use case, map the error. No logic in `src-tauri`.
- The UI refers to items by id and never sends a raw path to the engine.
- Capabilities grant the minimum. No shell access and no broad file-system scope.
- Long work never runs on the main thread; progress travels as events.
- Strict TypeScript, no `any`. Components stay small, and state lives in one store per screen.
- Every string goes through the translation files, in Spanish and English.
- Everything works from the keyboard, respects reduced motion and never relies on colour alone.

## Tests

Each bug fix starts with a test that fails. Every mover and repairer needs a round trip: apply,
verify, undo, and compare the tree with the original.

Tests never touch real files: `swipesort-fixtures` builds invented disks in temporary folders.
The tests that kill the process at every step take about two minutes; to run only them:

```bash
cargo test -p swipesort-ops --test engine -- cuts
```
