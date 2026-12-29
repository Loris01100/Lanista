//! `learned --duels 10000 --min-win-rate 60 --min-recruit-win-rate 40 --replays 20`: for
//! each class and level whose network was exported (`assets/ai/<class>-<level>.json`), plays
//! that many career duels (seeds 0 and up) of the network against the utility AI, as
//! training sets them up, prints its win rate overall and by arena kind, and fails if one is
//! under its level's minimum (in %: `--min-win-rate` for veterans, `--min-recruit-win-rate`
//! for recruits, whose network is a lightly trained one), if a duel among the first
//! `--replays` of each played again from its seed gives another log, or if no network was
//! exported. The phase 7 milestone.

use std::fmt::Write as _;
use std::process::ExitCode;

use lanista_core::combat::ArenaKind;
use lanista_core::design_data::DesignData;
use lanista_core::fighter::ClassId;
use lanista_core::learned::MODELS_DIR;
use rayon::prelude::*;
use tools::learned::{Duel, Level, Tally, play_duel};
use tools::{one_decimal, options};

fn main() -> ExitCode {
    let defaults = [
        ("--duels", 10_000),
        ("--min-win-rate", 60),
        ("--min-recruit-win-rate", 40),
        ("--replays", 20),
    ];
    let [duels, min_win_rate, min_recruit_win_rate, replays] =
        match options(std::env::args().skip(1), defaults) {
            Ok([0, ..]) => {
                eprintln!("--duels must be at least 1");
                return ExitCode::from(2);
            }
            Ok([_, 101..=u64::MAX, ..] | [_, _, 101..=u64::MAX, _]) => {
                eprintln!("--min-win-rate and --min-recruit-win-rate are percentages, at most 100");
                return ExitCode::from(2);
            }
            Ok(values) => values,
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        };
    let data = match DesignData::load() {
        Ok(data) => data,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };

    let mut played = 0;
    let mut too_weak = 0;
    let mut not_replayed = 0;
    println!(
        "{duels} career duels per network against the utility AI, win rate (%), \
         minimum {min_win_rate} ({min_recruit_win_rate} for recruits)"
    );
    println!(
        "{:<16} {:<8} {:>7} {:>7} {:>7} {:>7}",
        "class", "level", "all", "Sand", "Pillars", "Narrow"
    );
    for ((index, class), models) in (0_u32..).zip(&data.classes).zip(&data.models) {
        for level in Level::ALL {
            let Some(model) = level.model(models) else {
                println!("{:<16} {:<8} no network", class.key, format!("{level:?}"));
                continue;
            };
            played += 1;
            // Each duel is independent: parallel across duels, never inside one.
            let results: Vec<Duel> = (0..duels)
                .into_par_iter()
                .map(|seed| play_duel(&data, ClassId(index), model, seed, seed < replays))
                .collect();
            let rate = |tally: Tally| one_decimal(tally.wins * 100, tally.fights);
            let all = Tally::of(&results, |_| true);
            let kinds = ArenaKind::ALL.map(|kind| rate(Tally::of(&results, |d| d.kind == kind)));
            let minimum = match level {
                Level::Recruit => min_recruit_win_rate,
                Level::Veteran => min_win_rate,
            };
            let mut flags = String::new();
            if !all.reaches(minimum) {
                too_weak += 1;
                flags.push_str("  too weak");
            }
            let differ = results
                .iter()
                .filter(|d| d.replayed_the_same == Some(false))
                .count();
            if differ > 0 {
                not_replayed += differ;
                let _ = write!(flags, "  {differ} replay(s) differ");
            }
            println!(
                "{:<16} {:<8} {:>7} {:>7} {:>7} {:>7}{flags}",
                class.key,
                format!("{level:?}"),
                rate(all),
                kinds[0],
                kinds[1],
                kinds[2],
            );
        }
    }
    if played == 0 {
        println!("no network in {MODELS_DIR}: export them first (python/export.py)");
        return ExitCode::FAILURE;
    }
    if too_weak > 0 || not_replayed > 0 {
        println!(
            "{too_weak} network(s) under their level's minimum, {not_replayed} duel(s) replayed \
             differently"
        );
        return ExitCode::FAILURE;
    }
    println!(
        "every network wins at least {min_win_rate} % ({min_recruit_win_rate} % for recruits) \
         and replays the same"
    );
    ExitCode::SUCCESS
}
