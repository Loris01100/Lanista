//! The standard duel, set up from a seed: the same in the game, the tools
//! (`simulate`, `calibrate`) and the tests; [`loadout_duel`] sets up `batch`'s.

use std::sync::Arc;

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::ai::{CombatAi, UtilityAi};
use crate::combat::{Arena, Element, Floor, Vec2, run};
use crate::design_data::DesignData;
use crate::fighter::appearance::Appearance;
use crate::fighter::equipment::OffHand;
use crate::fighter::{ClassId, Fighter, FighterId, Stats};
use crate::learned::LearnedAi;

/// A fight lasts at most one minute.
pub const MAX_TICKS: u32 = 1800;
/// Floor size, in meters.
pub const ARENA_SIZE: f64 = 20.0;
/// Same stats for everyone, so only the classes make a difference.
pub const STATS: Stats = Stats {
    hp: 100,
    melee_attack: 20,
    ranged_attack: 20,
    accuracy: 30,
    speed: 30,
    melee_defense: 10,
    ranged_defense: 10,
};

/// A duel set up from `seed`: random classes, fighter 0 starts in the left quarter,
/// fighter 1 in the right quarter, each with a random look, on a floor of a random element
/// (every continent's colosseums have one). The arena gets the same seed and `data`'s
/// combat rules.
///
/// # Panics
/// If `data` has no class, which [`DesignData::from_ron`] rejects: a bug, not a data error.
#[must_use]
pub fn random_duel(data: &DesignData, seed: u64) -> Arena {
    assert!(!data.classes.is_empty(), "no class in the design data");
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let class_count = u32::try_from(data.classes.len()).unwrap_or(u32::MAX);
    let mut fighter = |id: u32, x_min: f64| {
        let class = ClassId(rng.random_range(0..class_count));
        let x = rng.random_range(x_min..x_min + ARENA_SIZE / 4.0);
        let y = rng.random_range(1.0..ARENA_SIZE - 1.0);
        let class_data = data.class(class).expect("drawn among the loaded classes");
        Fighter::new(FighterId(id), class, class_data, STATS, Vec2::new(x, y))
    };
    let mut fighters = vec![fighter(0, 1.0), fighter(1, ARENA_SIZE * 3.0 / 4.0 - 1.0)];
    // Drawn last: the duel of a seed stays the one it was before looks.
    for f in &mut fighters {
        f.appearance = Appearance::random(&mut rng, &data.fighter.appearance);
    }
    let element = Element::ALL[rng.random_range(0..Element::ALL.len())];
    let mut arena = Arena::new(ARENA_SIZE, ARENA_SIZE, fighters, seed).with_rules(&data.combat);
    arena.element = Some(element);
    arena
}

/// The duel of class `sides[0].0` in its loadout `sides[0].1` against class `sides[1].0`
/// in its loadout `sides[1].1`, on `floor`, both with the standard [`STATS`] changed by
/// their loadout (`LoadoutData::stats`, neither ambidextrous, both at ease with it, a
/// shield guarding): set up as a colosseum's duel (`CareerFighter::duel_arena`), at 15 %
/// and 85 % of the width,
/// mid-height, the fighters' throwing spells hitting with the floor's element. What
/// `batch` measures the balance with.
///
/// # Panics
/// If a class is not among `data`'s: a bug, not a data error.
#[must_use]
pub fn loadout_duel(
    data: &DesignData,
    sides: [(ClassId, usize); 2],
    floor: Floor,
    seed: u64,
) -> Arena {
    let layout = data.combat.arenas.get(floor.kind);
    let (width, middle) = (layout.width, layout.height / 2.0);
    let fighters = [0.15, 0.85]
        .into_iter()
        .zip(sides)
        .zip(0..)
        .map(|((x, (class, loadout)), id)| {
            let class_data = data.class(class).expect("one of the loaded classes");
            let position = Vec2::new(width * x, middle);
            let equipment = &data.fighter.equipment;
            let stats = class_data
                .loadout(loadout)
                .map_or(STATS, |l| l.stats(STATS, false, equipment));
            let mut fighter =
                Fighter::in_loadout(FighterId(id), class, (class_data, loadout), stats, position);
            if fighter.off_hand == OffHand::Shield {
                fighter.shield_percent = equipment.shield_defense_percent;
            }
            fighter
        })
        .collect();
    Arena::new(width, layout.height, fighters, seed)
        .with_rules(&data.combat)
        .with_layout(layout, floor.element)
}

/// The AI of every fighter of `arena`: its learned model's ([`LearnedAi`]), the utility
/// AI without one.
#[must_use]
pub fn ais(arena: &Arena) -> Vec<Box<dyn CombatAi>> {
    arena
        .fighters
        .iter()
        .map(|f| match &f.model {
            Some(model) => Box::new(LearnedAi(Arc::clone(model))) as Box<dyn CombatAi>,
            None => Box::new(UtilityAi),
        })
        .collect()
}

/// Plays the fight to its end, or its time limit (`Arena::max_ticks`), each fighter
/// with its AI (see [`ais`]).
pub fn play(arena: &mut Arena) {
    let mut ais = ais(arena);
    let ticks = arena.max_ticks;
    run(arena, &mut ais, ticks);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::ArenaKind;

    #[test]
    fn same_seed_same_duel() {
        let data = DesignData::load().unwrap();
        assert_eq!(random_duel(&data, 3), random_duel(&data, 3));
        assert_ne!(random_duel(&data, 3), random_duel(&data, 4));
    }

    #[test]
    fn a_loadout_duel_throws_what_its_floor_holds() {
        let data = DesignData::load().unwrap();
        let (class, loadout, thrown) = (0..data.classes.len())
            .flat_map(|c| (0..data.classes[c].loadouts.len()).map(move |l| (c, l)))
            .find_map(|(c, l)| {
                let spells = data.classes[c].spells_in(l);
                let thrown = spells
                    .into_iter()
                    .find_map(|s| s.thrown.get(&Element::Stone).map(|t| t.power))?;
                Some((ClassId(u32::try_from(c).unwrap()), l, thrown))
            })
            .expect("a loadout throwing stone");
        let floor = Floor::new(ArenaKind::Narrow, Element::Stone);
        let arena = loadout_duel(&data, [(class, loadout), (ClassId(0), 0)], floor, 5);
        assert!(arena.fighters[0].spells.iter().any(|s| s.power == thrown));
        assert_eq!(arena.width, data.combat.arenas.narrow.width);
        assert!(arena.fighters[0].position.x < arena.fighters[1].position.x);
        assert_eq!(
            arena,
            loadout_duel(&data, [(class, loadout), (ClassId(0), 0)], floor, 5)
        );
    }

    /// A class's loadouts each play their own fight: against any class, with the same
    /// seed, the fight changes with the loadout far more often than not.
    #[test]
    fn two_loadouts_of_a_class_do_not_play_the_same_fight() {
        let data = DesignData::load().unwrap();
        let floor = Floor::new(ArenaKind::Sand, Element::Stone);
        let classes = || (0..data.classes.len()).map(|c| ClassId(u32::try_from(c).unwrap()));
        for class in classes() {
            for opponent in classes() {
                let log = |loadout, seed| {
                    let mut arena =
                        loadout_duel(&data, [(class, loadout), (opponent, 0)], floor, seed);
                    play(&mut arena);
                    arena.log
                };
                let same = (0..20).filter(|&seed| log(0, seed) == log(1, seed)).count();
                assert!(
                    same < 5,
                    "class {class:?} against {opponent:?}: {same} fights out of 20 the same"
                );
            }
        }
    }
}
