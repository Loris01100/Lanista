# AGENTS.md

This file provides guidance to AI coding agents (Codex, Claude Code…) when working with code in this repository.

## Project

Lanista is a gladiator-management game written in Rust (solo developer, Steam target, Windows + Linux/Steam Deck). What is done, in progress and next: the « En cours / prochaine étape » section at the top of the roadmap README. Each finished phase's milestone is a test: phase 4 `a_whole_season_is_played_saved_and_reloaded`, phase 6 `three_fights_are_watched_together_one_of_them_a_melee_of_twenty`, phase 6 bis `three_seasons_where_a_club_becomes_a_rival_one_closes_and_one_is_founded` (all in `club_screen/tests.rs`), phase 5 `three_seasons_live_without_the_player` and phase 7 bis `three_seasons_where_the_player_builds_a_renowned_school_and_loses_it_while_rivals_build` (both in `state/tests/world.rs`).

## Docs

All in French. Read only the parts the task needs:

- [docs/feuille_de_route/README.md](docs/feuille_de_route/README.md): the technical roadmap: current state, stack, crates and their dependency rules, determinism rules, the list of phases and their milestones.
- `docs/feuille_de_route/phase-<n>.md` (`phase-5-bis.md`, `phase-6-bis.md`): what each phase holds and how it was built, the place to look for how an existing feature works.
- [docs/Gladiator_Manager_Plan_de_conception.md](docs/Gladiator_Manager_Plan_de_conception.md): gameplay rules (fighters, combat formulas, economy, colosseums, competitions).
- [docs/Formats_graphiques.md](docs/Formats_graphiques.md): sprite, arena and sound formats, Aseprite export settings.
- [docs/feuille_de_route/phase-7.md](docs/feuille_de_route/phase-7.md): also how to set up Python and train the learned AI (`lanista_py`, `python/`).
- `crates/<crate>/AGENTS.md`: that crate's conventions and pitfalls.

## Source of truth

Before implementing a feature, find what the roadmap says about it: the « En cours / prochaine étape » section of the README, then the sections of the phase file that cover it. Phase files are long (up to 90 KB): search them (`grep -n` on the feature's names, then read around the hits) rather than reading them whole. When behavior, architecture or data diverge from them, update that phase's file (or the README for architecture) in the same change, in French: what the feature does and the names to find it by, not a restatement of the code.

## Commands

```sh
cargo build                          # whole workspace
cargo run -p lanista                 # the game executable
cargo run --release -p tools --bin simulate -- --seed 42    # one duel, log and report
cargo run --release -p tools --bin batch -- --seeds 100     # every loadout against every other, in each arena and floor; fails on a class or loadout out of 40-60 %, a matchup over 70 %, twin loadouts or over 1 % of fights without a winner; --boldness 0 to 100 lets the fighters give up
cargo run --release -p tools --bin career -- --seed 7 --weeks 10  # one fighter's weeks
cargo run --release -p tools --bin temperaments -- --worlds 8     # careers by temperament and trait, clubs closed, in worlds without the player
cargo run --release -p tools --bin save_size -- --seasons 10     # the save's weight, write and read times and heaviest parts after 1, 3 and 10 seasons
cargo run --release -p tools --bin world_map                      # redraw the world map's land (assets/ui/world_*.png) from crates/tools/geo
cargo run --release -p tools --bin calibrate -- --fights 20000    # fit data/stat_model.ron on real duels
cargo run --release -p tools --bin compare -- --fights 20000      # real duels against the model, fails on a gap over --tolerance points
cargo run --release -p tools --bin learned -- --duels 10000     # each exported network against the utility AI, by class, level and arena; fails under --min-win-rate % (--min-recruit-win-rate for recruits) or on a replay that differs
cargo test                           # all crates
cargo test -p lanista_core <name>    # single test (substring filter)
cargo bench -p lanista_core          # melee and week timings (criterion, benches/melee.rs, benches/world.rs)
cargo bench -p lanista_core --bench instructions  # instructions counted by Callgrind (gungraun, benches/instructions.rs): Linux only, needs valgrind and `cargo install gungraun-runner --version <gungraun's in Cargo.lock>`
cargo mutants -p lanista_core -f <file>  # mutation testing: changes no test catches (slow, one file at a time; on Windows, run from a git worktree)
git diff origin/develop... > pr.diff && cargo mutants -p lanista_core --in-diff pr.diff  # the same, only on the lines the branch changes (what CI runs)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo machete                        # unused dependencies
cargo deny check                     # advisories, licenses, sources (deny.toml)
uvx ruff check python && uvx ruff format --check python  # the Python scripts (python/ruff.toml)
cargo llvm-cov --workspace --lcov --output-path lcov.info  # coverage for SonarQube Cloud, before a local scan
uvx git-cliff -o CHANGELOG.md        # regenerate the changelog from the commit messages (cliff.toml)
```

On Linux, linking `lanista` needs the ALSA headers (`libasound2-dev`) for macroquad's audio.

Python module `lanista_py` (PyO3, cdylib, no Rust tests): create `python/.venv` once (`py -m venv python/.venv`, then `pip install -r python/requirements.txt` inside it: pinned versions, torch's CPU build), activate it, then `maturin develop -m crates/lanista_py/Cargo.toml` and `python python/lanista_env.py` (checks the Gymnasium environment and plays duels in parallel); `python python/train.py <class> duel` trains a class (then `melee`), `--steps 4096 --envs 2 --check 20` as a quick check, and `python python/export.py --version N` exports the models; `python python/train_all.py --version N` does it all unwatched (every class side by side: duel, melee, a second melee pass, export; a night).

CI ([.github/workflows/ci.yml](.github/workflows/ci.yml)) runs all of the above; clippy and tests run on both Windows and Linux so determinism breaks show up. The `python` job, besides ruff, builds `lanista_py` in a venv cached on `python/requirements.txt` (bump a version there to refresh it), runs `lanista_env.py`, a training of a few thousand steps (duel then melee, `gladiateur`) and the export, so a `lanista_core` change that breaks training fails CI. On pull requests into `develop` only (a release's diff would take hours, on lines already tested), the `mutants` job runs `cargo mutants --in-diff` on the lines the pull request changes in `lanista_core` (`--in-place`, the Linux `test` job's cache restored): a mutant no test catches is a warning, listed in the job's summary and annotated on its line. A mutant that changes nothing (equivalent code) is excluded, with its reason, in [.cargo/mutants.toml](.cargo/mutants.toml). It is not required by the rulesets and never fails on missed mutants or timeouts (`continue-on-error`, capped at 60 minutes); measured locally, a six-mutant diff takes 2 minutes with a warm build. On pull requests too, the `instructions` job runs the counted benches (`benches/instructions.rs`: one decision of each AI and one tick in a melee of 20, the first week of a new world) on the base, saved as a gungraun baseline, then on the pull request's commit, and writes each bench's instructions and change into the job's summary (`.github/instructions.jq`), with a warning over `THRESHOLD` (+10 %); like `mutants`, `continue-on-error` and not required. Instruction counts, unlike times, are the same from one run and runner to the next; the whole bench takes about a minute under Valgrind. Each push to `main` also runs the SonarQube Cloud analysis with coverage (`sonar` job, `sonar-project.properties`, `SONAR_TOKEN` repository secret; automatic analysis is off in SonarQube Cloud). Pull requests into `develop` fail fast (a failing `lint` or OS cancels the rest of the run); pull requests into `main` run every job but `mutants` to the end. A new push to a pull request cancels that pull request's run still going (`concurrency`); pushes to `develop` and `main` are never cancelled, since they save the caches. Every job has a `timeout-minutes` of about two to three times its longest run, cold cache included (`test` 45, `instructions` 40, `python` and `sonar` 30, `lint` 10): raise it there if a job legitimately grows past it. Any clippy warning fails CI, and the `pedantic` group is on for the whole workspace (`[workspace.lints.clippy]` in the root `Cargo.toml`; each crate has `[lints] workspace = true`, which a new crate must add too). Fix a lint rather than silencing it, or use a local `#[expect(clippy::…, reason = "…")]`. Package metadata (edition, authors, repository, `license`, `publish = false`) lives in `[workspace.package]` and each crate inherits it with `<field>.workspace = true`; a new crate must do the same. The code is licensed `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`); the assets are all rights reserved, except files taken from elsewhere, which keep their own license (`assets/LICENSE`).

`[profile.dev.package."*"] opt-level = 2` and `[profile.dev.package.lanista_core] opt-level = 1` in the root `Cargo.toml` are deliberate: simulations are too slow unoptimized in debug (the test suite takes five times longer without the second). So is `debug = "line-tables-only"` (dependencies: none): backtraces keep file and line, a debugger cannot show variables, and a rebuild after an edit takes 4 s instead of 7.

## Crates

`lanista_core` (pure game logic), `reesch` (generic engine, macroquad + egui), `lanista` (the game binary), `lanista_py` (PyO3 module for RL training), `lanista_ia_onnx` (ONNX inference with `tract`, tests only: the game plays the learned AI in `lanista_core::learned`), `tools` (command-line binaries). The workspace picks up any `crates/*` automatically.

## Architecture rules (enforced by crate dependencies)

`cargo deny check` enforces the forbidden dependencies below through `[bans] deny` + `wrappers` in [deny.toml](deny.toml). A new crate that may legitimately depend on a banned crate must be added to its `wrappers`; `lanista_ia_onnx`, `lanista_py` and `tools` are listed there.

- `lanista_core` must never depend on macroquad, egui, tract or pyo3 — logic is runnable headless (tools, tests, Python training).
- `reesch` must never depend on `lanista_core`; it stays game-agnostic. Only add engine features a current game phase needs.
- Refer to entities by IDs (`FighterId(u32)`) stored in `Vec`/tables, not references.
- A week is a function (`next_week(&mut GameState, &Decisions)`), a combat step is a function (`tick(&mut Arena, &mut [Box<dyn CombatAi>])`). UI only builds decisions and reads state.
- Logic runs at a fixed tick rate; rendering interpolates. Speed-ups just run more ticks per frame.
- Design data (classes, spells, arenas) lives in RON files under `data/`, not in code. Saves are JSON, versioned with migrations from the Steam release on (see Validation).

## Naming

All code is in English: modules, types, functions, variables, constants, test names, code file names, comments. Only player-facing text and the `docs/` documents stay in French. The design plan's French stat abbreviations map to `hp` (PV), `melee_attack` (AC), `ranged_attack` (AL), `speed` (VIT), `melee_defense` (DC), `ranged_defense` (DL).

## Determinism (in `lanista_core`)

Same seed must replay the same combat across Windows and Linux (cloud saves, replays). [crates/lanista_core/clippy.toml](crates/lanista_core/clippy.toml) enforces these with `disallowed-types`/`disallowed-methods`; it applies to that crate only, and replaces any root `clippy.toml` for it.

- No `HashMap`/`HashSet` — use `BTreeMap` or sorted `Vec`.
- Float math (`sin`, `sqrt`, …) via `libm`, not `f32`/`f64` methods.
- One `ChaCha8Rng` per combat seeded explicitly; never `thread_rng()`.
- No wall-clock time (`Instant::now`); logic only knows ticks.
- Parallelize across independent combats (rayon), never inside one.

## Validation

Before handing off code changes, run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`; run `cargo machete` and `cargo deny check` too when dependencies changed. In Claude Code, hooks in `.claude/settings.json` (`.claude/hooks/`) do the first three for you: `cargo fmt --all` after each Rust file edit made with Write or Edit and again on every stop (so Rust changed through Bash is formatted too), then clippy and the whole test suite when you stop, their errors sent back to you. So in Claude Code, never run clippy or the whole suite yourself; run `cargo fmt --all` yourself only before something that needs formatted code mid-turn (a push, a `/pr`), since the stop hook formats after it; while working, run only the tests that cover your change (`cargo test -p <crate> <name>`). Saves are not versioned until the Steam release: a change to the saved types needs no new version nor migration (`docs/feuille_de_route/phase-10.md` describes the versioning to bring back at the release). Add dependencies with `cargo add`; roadmap versions are indicative. Prefer `try_from` over `as` for narrowing casts (pedantic flags `as`).

Tests: `proptest` for invariants (HP never above max, a combat always ends), `insta` snapshots for reference combats (a seed always produces the same log). Review snapshot changes with `cargo insta review` and commit the `.snap` files; CI sets `CI=true`, so a missing or changed snapshot fails.

## Git

- Never commit: the developer reviews and commits every change. After changing files, end the reply with a proposed commit message in a code block.
- Commit messages: lowercase type, a space before the colon, short summary: `feat : …`, `fix : …`, `chore : …`, `docs : …`, `test : …`.
- `CHANGELOG.md` is generated by `git-cliff` (`cliff.toml`) from the commit summaries: one section per phase tag, an « En cours » section for what comes after the last one; `feat`, `fix`, `perf`, `refactor`, `docs` and `test` commits each get a group, merges, `chore`, `ci` and dependency bumps stay out. Never edit it by hand. It is regenerated by hand, not by CI (CI would have to push a commit onto protected branches): before `/release`, in a `docs : update the changelog` commit on a branch into `develop`, and again after a phase tag is set, so « En cours » becomes that phase's section.
- Never tag, push or publish without an explicit request. A tag marks a numbered phase's milestone (`phase-0`, `phase-1`…); « bis » phases get none.
- `Cargo.lock` is committed (binary project).
- `.githooks/pre-commit` rejects unformatted code; enable once per clone with `git config core.hooksPath .githooks`.
- Git LFS tracks `*.png`, `*.ogg`, `*.wav`, `*.aseprite`, `*.ttf`, `*.otf`; line endings normalized to LF.
- One branch per feature, cut from `develop` and merged into it by pull request (auto-merge once CI is green); `develop` goes into `main` by a release pull request the developer merges by hand. Rulesets protect both branches (pull request required, `lint`, `python` and both `test` jobs green, no deletion nor force push); the repository admin may bypass them on `develop` only. `main` is always working. In Claude Code, `/pr` pushes the committed branch and opens its pull request into `develop` with auto-merge on, written in English on the template [.github/pull_request_template.md](.github/pull_request_template.md); `/release` opens the `develop` → `main` pull request and never merges it (`.claude/skills/`).
- Issues: in French, through the forms in `.github/ISSUE_TEMPLATE/` (blank issues are off), each with a size label `court`, `moyen` or `long` that [.github/workflows/issues.yml](.github/workflows/issues.yml) sets from the form; an agent creating one with `gh issue create` passes `--label court|moyen|long` itself, besides its type label. The same workflow closes the issues a pull request names (`Closes #N`, `Fixes #N`) when it merges into `develop`, since GitHub itself only does so on `main`.
