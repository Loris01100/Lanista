//! What the timed benches (`melee.rs`) and the counted ones (`instructions.rs`) share:
//! a melee of 20 generated fighters, and design data with a learned model for every class.

use std::sync::Arc;

use lanista_core::combat::{Arena, ArenaKind, Element, Floor, Vec2, tick};
use lanista_core::design_data::DesignData;
use lanista_core::duel::ais;
use lanista_core::fighter::FighterId;
use lanista_core::fighter::career::CareerFighter;
use lanista_core::fighter::equipment::Refused;
use lanista_core::learned::{ClassModels, Layer, Model, Network};
use lanista_core::learning::Senses;
use lanista_core::melee::melee_arena;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// The hidden layers of the trained networks: `MlpPolicy`'s default in
/// `stable_baselines3`, which `python/train.py` keeps.
const HIDDEN: [usize; 2] = [64, 64];

/// Ticks played before measuring a melee in the thick of it: 10 s, 20 fighters still around,
/// the next tick a decision's.
const BUSY_TICKS: u32 = 300;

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
pub fn with_learned_models(mut data: DesignData) -> DesignData {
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
pub fn melee(data: &DesignData, kind: ArenaKind, seed: u64) -> Arena {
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

/// The melee of 20 on pillars, `BUSY_TICKS` played, each fighter on its own AI: the
/// learned one when `data` gives its class a model, else the utility AI.
pub fn busy_melee(data: &DesignData) -> Arena {
    let mut arena = melee(data, ArenaKind::Pillars, 1);
    let mut ais = ais(&arena);
    for _ in 0..BUSY_TICKS {
        tick(&mut arena, &mut ais);
    }
    arena
}
