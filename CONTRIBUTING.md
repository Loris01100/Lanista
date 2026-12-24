# Contributing to Lanista

Thanks for your interest! Lanista is a solo project, but issues and pull requests are welcome. This page explains how to build the game, the rules the code follows, and how a change gets in.

## Languages

- **This file and the [README](README.md)** are in English.
- **Code** is in English: modules, types, functions, variables, test names, comments.
- **Player-facing text** is in French first: it lives in Fluent files (`assets/lang/<language>.ftl`), and `fr.ftl` is the reference every other language must match.
- **Design documents** (`docs/`) are in French, and stay so: they are the source of truth for the game's rules and the roadmap. Reading them through a translator is fine; if a change needs to update them, write it in French as best you can, or ask in the pull request and it will be done for you.
- **Issues** go through French forms, but you may fill them in English. **Pull requests** are written in English.

## Prerequisites

- Stable Rust through `rustup` (at least the `rust-version` of the root `Cargo.toml`).
- Git LFS (`git lfs install`), before cloning: images, sounds and fonts are LFS files.
- On Linux, the ALSA headers for macroquad's audio (`libasound2-dev` on Debian/Ubuntu, `alsa-lib-devel` on Fedora).
- Optional: Python 3 and [maturin](https://www.maturin.rs/) only to train the combat AI (`crates/lanista_py`, `python/`); see `docs/feuille_de_route/phase-7.md`.

Once per clone, enable the hook that rejects unformatted code:

```sh
git config core.hooksPath .githooks
```

## Building and checking

```sh
cargo run -p lanista                          # the game
cargo test                                    # all crates
cargo test -p lanista_core <name>             # one test (substring filter)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo machete                                 # unused dependencies, if you changed some
cargo deny check                              # advisories, licenses, banned crates, if you changed dependencies
```

CI runs all of these on Windows and Linux, and any clippy warning fails it: the `pedantic` group is on for the whole workspace. Fix a lint rather than silencing it, or use a local `#[expect(clippy::…, reason = "…")]`. Prefer `try_from` over `as` for narrowing casts. Add dependencies with `cargo add`.

The `tools` crate holds command-line binaries for balance and measures (`simulate`, `batch`, `career`, `save_size`…); [AGENTS.md](AGENTS.md) lists them with their arguments.

## Architecture

| Crate | Role |
| --- | --- |
| `lanista_core` | Game logic, headless: never depends on macroquad, egui, tract or pyo3 |
| `reesch` | Generic engine: never depends on `lanista_core`, stays game-agnostic |
| `lanista` | The game executable |
| `lanista_py` | Python module (PyO3) for training the combat AI |
| `lanista_ia_onnx` | Checks the exported AI models with `tract`, in tests only |
| `tools` | Command-line tools |

`cargo deny check` enforces these dependency bans. Entities are referred to by IDs (`FighterId(u32)`) in tables, not by references. A week is a function (`next_week`), a combat step is a function (`tick`): the UI only builds decisions and reads state. Design data (classes, spells, arenas, world) lives in RON files under `data/`, not in code.

## Determinism

The same seed must replay the same combat on Windows and Linux. In `lanista_core`, `crates/lanista_core/clippy.toml` enforces most of these rules:

- No `HashMap` or `HashSet`: use `BTreeMap` or a sorted `Vec`.
- Float math (`sin`, `sqrt`, …) through `libm`, never the `f32`/`f64` methods.
- One `ChaCha8Rng` per combat, seeded explicitly; never `thread_rng()`.
- No wall-clock time (`Instant::now`): logic only knows ticks.
- Parallelize across independent combats (rayon), never inside one.

Tests use `proptest` for invariants and `insta` snapshots for reference combats. If your change alters a snapshot on purpose, review it with `cargo insta review` and commit the `.snap` files.

## Issues

Open issues through the forms (bug, improvement, other); blank issues are off. Each form asks for a size (`court`, `moyen`, `long`), which becomes a label. For anything beyond a small fix, open an issue before writing code, so we can agree on the approach: the roadmap (`docs/feuille_de_route/README.md`) says what is planned and in which order.

## Branches and pull requests

- Cut a branch from `develop` (`feat/…`, `fix/…`, `docs/…`) and open the pull request into `develop`, never `main`: `develop` goes into `main` by release pull requests.
- Fill in the [pull request template](.github/pull_request_template.md), with `Closes #N` for the issue it settles.
- CI must be green: `lint`, `python` and the Windows and Linux `test` jobs.
- If the change alters behavior, architecture or data, update the matching roadmap file (`docs/feuille_de_route/phase-<n>.md`, or the README for architecture) in the same pull request.
- Don't edit `CHANGELOG.md`: it is generated from commit messages by `git-cliff`.

Commit messages: a lowercase type, a space before the colon, a short summary.

```
feat : let a fighter retire at the end of a season
fix : keep the melee's last fighter in the arena
docs : explain the save format
```

Types: `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `chore`, `ci`.

## Licenses

The code is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in the work, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

The assets (`assets/`: graphics, sounds, texts, AI models) are all rights reserved; see [assets/LICENSE](assets/LICENSE). Please don't send assets in a pull request without discussing it in an issue first. A file taken from elsewhere must come with its license next to it, and that license must allow its use in the game.
