//! What the hot paths cost in instructions, counted by Callgrind (gungraun): one decision
//! of each AI and one tick in a melee of 20, and the first week of a new world. Unlike the
//! timed benches, the count stays the same from one run and one machine to the next, so CI
//! compares a pull request's with its base's (`instructions` job). Linux only, needs
//! Valgrind and `gungraun-runner` at gungraun's version:
//! `cargo bench -p lanista_core --bench instructions`.

// For the whole file: an attribute on the `main!` invocation would not reach what it expands to.
#![cfg_attr(
    target_os = "linux",
    expect(
        clippy::disallowed_macros,
        reason = "gungraun's main! reports its errors with eprintln"
    )
)]

#[cfg(target_os = "linux")]
mod common;

#[cfg(target_os = "linux")]
use std::{hint::black_box, sync::Arc};

#[cfg(target_os = "linux")]
use gungraun::{library_benchmark, library_benchmark_group, main};
#[cfg(target_os = "linux")]
use lanista_core::{
    ai::{Action, CombatAi, UtilityAi},
    combat::{Arena, tick},
    design_data::DesignData,
    duel::ais,
    fighter::FighterId,
    learned::LearnedAi,
    state::{Decisions, GameState, next_week},
};

/// The design data, as the game loads it: every class on the utility AI.
#[cfg(target_os = "linux")]
fn data() -> DesignData {
    DesignData::load().expect("load the design data")
}

/// The melee of 20 in the thick of it, and the first fighter's AI: the learned one or the
/// utility AI.
#[cfg(target_os = "linux")]
fn decision(learned: bool) -> (Arena, Box<dyn CombatAi>) {
    if learned {
        let arena = common::busy_melee(&common::with_learned_models(data()));
        let model = Arc::clone(arena.fighters[0].model.as_ref().expect("a learned model"));
        (arena, Box::new(LearnedAi(model)))
    } else {
        (common::busy_melee(&data()), Box::new(UtilityAi))
    }
}

/// The melee of 20 in the thick of it, and each fighter's AI.
#[cfg(target_os = "linux")]
fn busy_tick() -> (Arena, Vec<Box<dyn CombatAi>>) {
    let arena = common::busy_melee(&data());
    let ais = ais(&arena);
    (arena, ais)
}

/// A new world of 8 clubs, the club's suggested decisions for its first week, and the data.
#[cfg(target_os = "linux")]
fn first_week() -> (GameState, Decisions, DesignData) {
    let data = data();
    let state = GameState::new(8, &data);
    let decisions = state.suggested_decisions(&data);
    (state, decisions, data)
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::utility_ai(decision(false))]
#[bench::learned_ai(decision(true))]
fn decision_in_a_melee_of_20((arena, mut ai): (Arena, Box<dyn CombatAi>)) -> Action {
    black_box(ai.decide(black_box(&arena), FighterId(0)))
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::busy(busy_tick())]
fn tick_of_a_melee_of_20((mut arena, mut ais): (Arena, Vec<Box<dyn CombatAi>>)) -> Arena {
    tick(black_box(&mut arena), &mut ais);
    arena
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::first(first_week())]
fn week_of_the_world(
    (mut state, decisions, data): (GameState, Decisions, DesignData),
) -> GameState {
    next_week(black_box(&mut state), &decisions, &data);
    state
}

#[cfg(target_os = "linux")]
library_benchmark_group!(
    name = hot_paths,
    benchmarks = [
        decision_in_a_melee_of_20,
        tick_of_a_melee_of_20,
        week_of_the_world
    ]
);

#[cfg(target_os = "linux")]
main!(library_benchmark_groups = hot_paths);

#[cfg(not(target_os = "linux"))]
fn main() {}
