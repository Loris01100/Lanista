//! What `learned` does: plays career duels of a class's exported network
//! (`lanista_core::learned`) against the utility AI, as training sets them up, and checks
//! that a duel replayed from its seed gives the same log.

use std::sync::Arc;

use lanista_core::combat::{Arena, ArenaKind, Element, Floor};
use lanista_core::design_data::DesignData;
use lanista_core::duel::play;
use lanista_core::fighter::ClassId;
use lanista_core::fighter::career::CareerFighter;
use lanista_core::fighter::equipment::Refused;
use lanista_core::learned::{ClassModels, Model};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Which of a class's models plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Recruit,
    Veteran,
}

impl Level {
    pub const ALL: [Self; 2] = [Self::Recruit, Self::Veteran];

    /// The model of this level among `models`, if it was exported.
    #[must_use]
    pub fn model(self, models: &ClassModels) -> Option<&Arc<Model>> {
        match self {
            Self::Recruit => models.recruit.as_ref(),
            Self::Veteran => models.veteran.as_ref(),
        }
    }
}

/// How one duel ended for the network's fighter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duel {
    pub kind: ArenaKind,
    /// The network's fighter is the last one fighting; a duel at the time limit is no win.
    pub won: bool,
    /// Played twice from its seed, whether both logs match; `None` when not replayed.
    pub replayed_the_same: Option<bool>,
}

/// The duel of `seed`, as `Environment::reset` sets up training's: a floor of a drawn
/// kind and element, two generated fighters placed as in a career duel, fighter 0 drawn
/// until it is of `class`. Fighter 0 plays `model`, fighter 1 the utility AI. Gives the
/// drawn kind with the arena.
#[must_use]
pub fn learned_duel(
    data: &DesignData,
    class: ClassId,
    model: &Arc<Model>,
    seed: u64,
) -> (ArenaKind, Arena) {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let kind = ArenaKind::ALL[rng.random_range(0..ArenaKind::ALL.len())];
    let element = Element::ALL[rng.random_range(0..Element::ALL.len())];
    let fighter = loop {
        let fighter = CareerFighter::random(&mut rng, data);
        if fighter.class == class {
            break fighter;
        }
    };
    let opponent = CareerFighter::random(&mut rng, data);
    let floor = Floor { kind, element };
    let mut arena = fighter.duel_arena(&opponent, (floor, Refused::NONE), seed, data);
    arena.fighters[0].model = Some(Arc::clone(model));
    arena.fighters[1].model = None;
    (kind, arena)
}

/// Plays the duel of `seed` (see [`learned_duel`]) to its end, twice if `replay`.
#[must_use]
pub fn play_duel(
    data: &DesignData,
    class: ClassId,
    model: &Arc<Model>,
    seed: u64,
    replay: bool,
) -> Duel {
    let (kind, start) = learned_duel(data, class, model, seed);
    let mut arena = start.clone();
    play(&mut arena);
    let replayed_the_same = replay.then(|| {
        let mut again = start;
        play(&mut again);
        again.log == arena.log
    });
    Duel {
        kind,
        won: arena.is_over() && arena.fighters[0].is_fighting(),
        replayed_the_same,
    }
}

/// Wins out of fights.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub wins: u64,
    pub fights: u64,
}

impl Tally {
    /// The duels of `duels` that `keep` keeps.
    #[must_use]
    pub fn of(duels: &[Duel], keep: impl Fn(&Duel) -> bool) -> Self {
        duels
            .iter()
            .filter(|d| keep(d))
            .fold(Self::default(), |t, d| Self {
                wins: t.wins + u64::from(d.won),
                fights: t.fights + 1,
            })
    }

    /// At least `percent` % of wins; an empty tally never is.
    #[must_use]
    pub fn reaches(self, percent: u64) -> bool {
        self.fights > 0 && self.wins * 100 >= percent * self.fights
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lanista_core::learned::{Layer, Network};
    use lanista_core::learning::Senses;

    /// Every weight 0, so the bias alone picks `action`.
    fn always(action: usize, data: &DesignData) -> Arc<Model> {
        let senses = Senses::of(data);
        let mut bias = vec![0.0; senses.action_count()];
        bias[action] = 1.0;
        let network = Network {
            layers: vec![Layer {
                weights: vec![vec![0.0; senses.observation_size()]; senses.action_count()],
                bias,
                tanh: false,
            }],
        };
        Arc::new(Model::new(network, senses).unwrap())
    }

    #[test]
    fn the_network_plays_fighter_0_of_its_class_against_the_utility_ai() {
        let mut data = DesignData::load().unwrap();
        let model = always(0, &data);
        // Even when every class has a model, the opponent plays the utility AI.
        data.models = vec![
            ClassModels {
                recruit: Some(Arc::clone(&model)),
                veteran: Some(Arc::clone(&model)),
            };
            data.classes.len()
        ];
        let classes = u32::try_from(data.classes.len()).unwrap();
        for seed in 0..5 {
            let class = ClassId(seed % classes);
            let seed = u64::from(seed);
            let (kind, arena) = learned_duel(&data, class, &model, seed);
            assert_eq!(arena.fighters[0].class, class);
            assert_eq!(arena.fighters[0].model, Some(Arc::clone(&model)));
            assert_eq!(arena.fighters[1].model, None);
            assert_eq!((kind, arena), learned_duel(&data, class, &model, seed));
        }
    }

    #[test]
    fn a_network_that_only_waits_never_wins_and_replays_the_same() {
        let data = DesignData::load().unwrap();
        let model = always(0, &data);
        let duels: Vec<Duel> = (0..6)
            .map(|seed| play_duel(&data, ClassId(0), &model, seed, seed % 2 == 0))
            .collect();
        let tally = Tally::of(&duels, |_| true);
        assert_eq!(tally, Tally { wins: 0, fights: 6 });
        assert!(!tally.reaches(1));
        assert!(tally.reaches(0));
        for (seed, duel) in duels.iter().enumerate() {
            let replayed = (seed % 2 == 0).then_some(true);
            assert_eq!(duel.replayed_the_same, replayed);
        }
    }

    #[test]
    fn a_tally_counts_the_kept_duels() {
        let duel = |kind, won| Duel {
            kind,
            won,
            replayed_the_same: None,
        };
        let duels = [
            duel(ArenaKind::Sand, true),
            duel(ArenaKind::Sand, false),
            duel(ArenaKind::Narrow, true),
        ];
        let sand = Tally::of(&duels, |d| d.kind == ArenaKind::Sand);
        assert_eq!(sand, Tally { wins: 1, fights: 2 });
        assert!(sand.reaches(50));
        assert!(!sand.reaches(51));
        assert!(!Tally::of(&duels, |d| d.kind == ArenaKind::Pillars).reaches(0));
    }
}
