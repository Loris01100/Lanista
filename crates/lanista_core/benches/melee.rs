//! How long fights take to play, without drawing: a melee of 20 from start to end, one
//! tick of it (the game plays two to three a frame at x1), and the three fights a club
//! watches at once, one tick each in turn, as the combat screen plays them. Then the same
//! melee played by the learned AI: one decision, one second of fight and the whole fight,
//! next to the utility AI's. `cargo bench -p lanista_core`.

mod common;

use std::hint::black_box;
use std::sync::Arc;

use common::{busy_melee, melee, with_learned_models};
use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use lanista_core::ai::{CombatAi, UtilityAi};
use lanista_core::combat::{Arena, ArenaKind, TICKS_PER_SECOND, tick};
use lanista_core::design_data::DesignData;
use lanista_core::duel::{ais, random_duel};
use lanista_core::fighter::FighterId;
use lanista_core::learned::LearnedAi;

/// Gives every fighter of an arena its AI.
type AisOf = fn(&Arena) -> Vec<Box<dyn CombatAi>>;

/// The utility AI for every fighter of `arena`, learned model or not.
fn scripted(arena: &Arena) -> Vec<Box<dyn CombatAi>> {
    arena
        .fighters
        .iter()
        .map(|_| Box::new(UtilityAi) as Box<dyn CombatAi>)
        .collect()
}

/// Plays `ticks` ticks of `arena`, with `ais`.
fn play_for(arena: &mut Arena, ais: &mut [Box<dyn CombatAi>], ticks: u32) {
    for _ in 0..ticks {
        tick(arena, ais);
    }
}

/// Plays `arenas` one tick each in turn until all are over or out of time.
fn play_together(arenas: &mut [Arena]) {
    let mut ais: Vec<_> = arenas.iter().map(ais).collect();
    loop {
        let mut running = false;
        for (arena, ais) in arenas.iter_mut().zip(&mut ais) {
            if !arena.is_over() && arena.tick < arena.max_ticks {
                tick(arena, ais);
                running = true;
            }
        }
        if !running {
            break;
        }
    }
}

fn benches(c: &mut Criterion) {
    let data = DesignData::load().expect("load the design data");
    for kind in ArenaKind::ALL {
        let start = melee(&data, kind, 1);
        c.bench_function(&format!("melee of 20 on {kind:?}, start to end"), |b| {
            b.iter_batched(
                || vec![start.clone()],
                |mut arenas| play_together(black_box(&mut arenas)),
                BatchSize::SmallInput,
            );
        });
    }
    // One tick in the thick of it.
    let busy = busy_melee(&data);
    c.bench_function("one tick of a melee of 20", |b| {
        b.iter_batched(
            || (busy.clone(), ais(&busy)),
            |(mut arena, mut ais)| tick(black_box(&mut arena), &mut ais),
            BatchSize::SmallInput,
        );
    });
    let three = vec![
        melee(&data, ArenaKind::Sand, 2),
        random_duel(&data, 42),
        random_duel(&data, 7),
    ];
    c.bench_function("a melee of 20 and two duels together", |b| {
        b.iter_batched(
            || three.clone(),
            |mut arenas| play_together(black_box(&mut arenas)),
            BatchSize::SmallInput,
        );
    });
    learned(c);
}

/// The melee of 20 on pillars with every fighter on the learned AI: one decision and one
/// second of it, each next to the utility AI's, and the whole fight.
fn learned(c: &mut Criterion) {
    let data = with_learned_models(DesignData::load().expect("load the design data"));
    let start = melee(&data, ArenaKind::Pillars, 1);
    assert!(start.fighters.iter().all(|f| f.model.is_some()));
    let busy = busy_melee(&data);
    let first = FighterId(0);
    let model = Arc::clone(busy.fighters[0].model.as_ref().expect("a learned model"));
    c.bench_function("one decision in a melee of 20, learned AI", |b| {
        let mut ai = LearnedAi(Arc::clone(&model));
        b.iter(|| ai.decide(black_box(&busy), first));
    });
    c.bench_function("one decision in a melee of 20, utility AI", |b| {
        b.iter(|| UtilityAi.decide(black_box(&busy), first));
    });
    let seconds: [(&str, AisOf); 2] = [
        ("one second of a melee of 20, learned AI", ais),
        ("one second of a melee of 20, utility AI", scripted),
    ];
    for (name, ais_of) in seconds {
        c.bench_function(name, |b| {
            b.iter_batched(
                || (busy.clone(), ais_of(&busy)),
                |(mut arena, mut ais)| {
                    play_for(black_box(&mut arena), &mut ais, TICKS_PER_SECOND);
                },
                BatchSize::SmallInput,
            );
        });
    }
    c.bench_function("melee of 20 on Pillars, start to end, learned AI", |b| {
        b.iter_batched(
            || vec![start.clone()],
            |mut arenas| play_together(black_box(&mut arenas)),
            BatchSize::SmallInput,
        );
    });
}

criterion_group!(melees, benches);
criterion_main!(melees);
