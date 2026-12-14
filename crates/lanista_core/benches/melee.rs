//! How long fights take to play, without drawing: a melee of 20 from start to end, one
//! tick of it (the game plays two to three a frame at x1), and the three fights a club
//! watches at once, one tick each in turn, as the combat screen plays them. Then the same
//! melee played by the learned AI: one decision, one second of fight and the whole fight,
//! next to the utility AI's. `cargo bench -p lanista_core`.

use std::hint::black_box;
use std::sync::Arc;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use lanista_core::ai::{CombatAi, UtilityAi};
use lanista_core::combat::{Arena, ArenaKind, Element, Floor, TICKS_PER_SECOND, Vec2, tick};
use lanista_core::design_data::DesignData;
use lanista_core::duel::{ais, random_duel};
use lanista_core::fighter::FighterId;
use lanista_core::fighter::career::CareerFighter;
use lanista_core::fighter::equipment::Refused;
use lanista_core::learned::{ClassModels, Layer, LearnedAi, Model, Network};
use lanista_core::learning::Senses;
use lanista_core::melee::melee_arena;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// The hidden layers of the trained networks: `MlpPolicy`'s default in
/// `stable_baselines3`, which `python/train.py` keeps.
const HIDDEN: [usize; 2] = [64, 64];

/// A network of the trained ones' shape, with random weights: what a decision costs
/// does not depend on them.
fn random_model(data: &DesignData, seed: u64) -> Arc<Model> {
    let senses = Senses::of(data);
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let sizes: Vec<usize> = std::iter::once(senses.observation_size())
        .chain(HIDDEN)
        .chain(std::iter::once(senses.action_count()))
        .collect();
    let layers = sizes
        .windows(2)
        .enumerate()
        .map(|(i, pair)| Layer {
            weights: (0..pair[1])
                .map(|_| (0..pair[0]).map(|_| rng.random_range(-0.3..0.3)).collect())
                .collect(),
            bias: (0..pair[1]).map(|_| rng.random_range(-0.1..0.1)).collect(),
            tanh: i < HIDDEN.len(),
        })
        .collect();
    Arc::new(Model::new(Network { layers }, senses).expect("a network fitting the senses"))
}

/// `data` with a learned model for every class and level: the one of `assets/ai/` when
/// there is one, else a random network of the same shape.
fn with_learned_models(mut data: DesignData) -> DesignData {
    let senses = Senses::of(&data);
    let mut seed = 0;
    let mut models = std::mem::take(&mut data.models);
    models.resize(data.classes.len(), ClassModels::default());
    for class in &mut models {
        for model in [&mut class.recruit, &mut class.veteran] {
            seed += 1;
            if model.as_ref().is_none_or(|m| m.senses != senses) {
                *model = Some(random_model(&data, seed));
            }
        }
    }
    data.models = models;
    data
}

/// A melee of 20 generated fighters on `kind`'s floor.
fn melee(data: &DesignData, kind: ArenaKind, seed: u64) -> Arena {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let fighters = (0..20)
        .map(|id| {
            let f = CareerFighter::random(&mut rng, data);
            f.combat_fighter(FighterId(id), Refused::NONE, data, Vec2::new(0.0, 0.0))
        })
        .collect();
    melee_arena(
        fighters,
        Floor::new(kind, Element::Stone),
        seed,
        &data.combat,
    )
}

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
    // One tick in the thick of it: the first 10 s played, 20 fighters still around.
    let mut busy = melee(&data, ArenaKind::Pillars, 1);
    let mut busy_ais = ais(&busy);
    for _ in 0..300 {
        tick(&mut busy, &mut busy_ais);
    }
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
    // The thick of it, as above: 10 s played, the next tick a decision's.
    let mut busy = start.clone();
    let mut busy_ais = ais(&busy);
    play_for(&mut busy, &mut busy_ais, 300);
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
