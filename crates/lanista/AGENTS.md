# lanista

The game binary: the main menu (`title_screen.rs`), the club screen, the combat screen, saves.

- Every player text is a Fluent key of `assets/lang/<language>.ftl`, read with `lang::tr!("key", name = value)`; a grammar choice is passed as an English selector (`$role`). Tests check that each `tr!` key and each key of `fr.ftl` exist in every language's file, and that the theme's font has a glyph for each character; tests comparing texts stay in French, the default.
- egui only through `reesch::egui`; the theme is `theme.rs`; the UI is designed for an 800 px high window and scaled.
- `club_screen.rs` owns the `GameState` and only builds `Decisions` and reads the state; its views and pieces live in `club_screen/` (`colosseums.rs`, `market.rs`, `staff.rs`, `ludus.rs`, `fighter_sheet.rs` and `week.rs` for a fighter's sheet, `paper.rs`, `fights.rs`, `alerts.rs`, `windows.rs`, `widgets.rs`), its tests in `club_screen/tests.rs`, player texts in `texts.rs`. The market is split in `market/` (`lists.rs`, `cards.rs`, `outside.rs` for a fighter out of the club, `terms.rs` for the negotiation); the combat screen's panels over the fight are in `combat_screen/panels.rs`, its tests in `combat_screen/tests.rs`.
- Tests check that ten weeks on screen match the `career` tool, and that a watched fight matches `simulate` for the same seed: a change to how a week or a fight is played shows up there.
- A fight's decor is `arena_scene.rs`: `Setting` picks the sheet of `assets/arenas/` from the colosseum's continent and prestige, and the night for a title.
- A fighter shown in a view goes through `portrait::show`: it only asks for the picture, which `Portraits::draw` draws with the others of the frame before egui paints. Another screen that shows some owns a `Portraits` and calls `open`, `collect` and `draw` as `ClubScreen` does.
- The fight shown big is framed by `fight_camera.rs`, which follows the fighters standing in what `CombatScreen::frame` says the panels leave free: a panel moved or resized changes it too.
- Saves go to the platform data folder (`saves.rs`): `autosave.json` after every week (the two before it kept in `autosave-2.json`, `autosave-3.json`, offered by the main menu when it cannot be read), `save.json` on demand. « Signaler un bug » in the options zips `crash.txt`, the autosaves and the settings there (`bug_report.rs`).
