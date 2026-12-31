//! The learning AI's environment (phase 7): a duel or a melee of generated fighters played one
//! decision at a time by actions chosen from outside or by the utility AI, each fighter
//! seeing an observation and getting a reward. `lanista_py` exposes it to Python for training; the learned AI (`learned`) reads
//! the same observations.

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::Deserialize;

use crate::ai::{Action, CombatAi, UtilityAi};
use crate::combat::{
    Arena, ArenaKind, Element, Floor, Mine, Pillar, TICKS_PER_DECISION, Vec2, can_cast_on,
    edge_distance, of_use, path_direction, tick,
};
use crate::design_data::DesignData;
use crate::duel::{STATS, random_duel};
use crate::fighter::career::CareerFighter;
use crate::fighter::equipment::Refused;
use crate::fighter::form::Form;
use crate::fighter::illness::IllnessLevel;
use crate::fighter::injury::{Location, Severity, Side};
use crate::fighter::morale::Morale;
use crate::fighter::personality::{Personality, Temperament};
use crate::fighter::{Effect, Fighter, FighterId, Gauge, STAT_COUNT};
use crate::log::EventKind;
use crate::melee::melee_arena;

/// The weights of [`Environment::step`]'s rewards, from `data/learning.ron`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LearningRules {
    /// Weight of the hit points taken off, each hit as a share of its target's maximum.
    pub damage: f64,
    /// Reward of the winner, and minus that of each fighter out of the fight.
    pub win: f64,
    /// Taken off each fighter at each decision, so stalling does not pay.
    pub time_penalty: f64,
}

impl LearningRules {
    /// Every weight a number, none negative.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        [self.damage, self.win, self.time_penalty]
            .iter()
            .all(|w| w.is_finite() && *w >= 0.0)
    }
}

/// Directions of the move actions, clockwise from the right; their length is ignored.
const MOVES: [Vec2; 8] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(1.0, 1.0),
    Vec2::new(0.0, 1.0),
    Vec2::new(-1.0, 1.0),
    Vec2::new(-1.0, 0.0),
    Vec2::new(-1.0, -1.0),
    Vec2::new(0.0, -1.0),
    Vec2::new(1.0, -1.0),
];

/// Moves relative to the nearest opponent, after `MOVES`: towards it, around the pillars
/// as the utility AI walks (`path_direction`), then straight away from it. Chasing a
/// shooter or keeping away from a swordsman is then one action, not a direction to work
/// out from the opponent's offset.
const RELATIVE_MOVES: usize = 2;

/// Index of the first spell slot's action: after waiting and every move.
const SPELL_ACTIONS: usize = 1 + MOVES.len() + RELATIVE_MOVES;
/// Values of a fighter's own state in an observation, its loadout and class aside: hit
/// points, mana, endurance, elements carried, position, standing, surrender share, stats,
/// form, morale, boldness, ego and whether a berserker, injury by location, bleeding by
/// location, illness, refused armour, ease with its loadout.
const OWN_VALUES: usize = 7 + 1 + STAT_COUNT + 2 + 3 + 2 * BODY_PARTS + 1 + 1 + 1;
/// Head, body, then left and right arm and leg.
const BODY_PARTS: usize = 6;
/// Values of the arena: size, speed, time left, nearest pillar's offset and radius.
const ARENA_VALUES: usize = 7;
/// Mines seen, nearest first.
const MINES_SEEN: usize = 4;
/// Values of each mine seen: there, offset, armed, laid by the fighter itself.
const MINE_VALUES: usize = 5;
/// Values of each spell slot: castable, nearest opponent in reach, cooldown left.
const SPELL_VALUES: usize = 3;
/// Opponents seen, then allies seen, nearest first.
const OTHERS_SEEN: usize = 4;
/// Values of each other fighter seen, its loadout and class aside: there, hit points,
/// offset, distance, standing, share of its body parts bleeding.
const OTHER_VALUES: usize = 7;
// ponytail: fixed scales, larger arenas reading as 1; move to `data/` if melees outgrow it.
/// Meters an arena's side is measured against.
const ARENA_SCALE: f64 = 50.0;

/// A duel ([`Environment::reset`]) or a melee ([`Environment::reset_melee`]) whose
/// fighters are played from outside.
#[derive(Debug, Clone)]
pub struct Environment {
    data: DesignData,
    arena: Arena,
    senses: Senses,
}

/// What a fighter sees of a fight and can do in it, shaped by the design data: the
/// spell slots of actions and observations, the loadouts and the classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Senses {
    /// Spells of the class and loadout with the most, its auto attack aside: one slot
    /// each, then one for the auto attack.
    max_spells: usize,
    /// Loadouts of the class with the most.
    max_loadouts: usize,
    class_count: usize,
}

/// What a [`Environment::step`] gives back, one entry per fighter.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub observations: Vec<Vec<f64>>,
    pub rewards: Vec<f64>,
    /// The fight is over, or reached its time limit.
    pub done: bool,
}

/// Plays the action chosen from outside.
struct Chosen(Action);

impl CombatAi for Chosen {
    fn decide(&mut self, _: &Arena, _: FighterId) -> Action {
        self.0
    }
}

impl Environment {
    /// Ready to play the duel of seed 0.
    #[must_use]
    pub fn new(data: DesignData) -> Self {
        let senses = Senses::of(&data);
        let arena = random_duel(&data, 0);
        Self {
            data,
            arena,
            senses,
        }
    }

    /// Starts the duel of `seed`: two generated fighters on a drawn floor, as a career
    /// duel; gives each fighter's observation.
    pub fn reset(&mut self, seed: u64) -> Vec<Vec<f64>> {
        let (floor, fighters) = self.draw(seed, 2);
        let arena = fighters[0].duel_arena(&fighters[1], (floor, Refused::NONE), seed, &self.data);
        self.arena = arena;
        self.observations()
    }

    /// Starts the melee of `seed`: `count` generated fighters on a drawn floor, as the
    /// season-opening melee; gives each fighter's observation.
    pub fn reset_melee(&mut self, seed: u64, count: u32) -> Vec<Vec<f64>> {
        let (floor, fighters) = self.draw(seed, count);
        let fighters = (0..count)
            .zip(fighters)
            .map(|(id, fighter)| {
                let at = Vec2::new(0.0, 0.0);
                fighter.combat_fighter(FighterId(id), Refused::NONE, &self.data, at)
            })
            .collect();
        self.arena = melee_arena(fighters, floor, seed, &self.data.combat);
        self.observations()
    }

    /// The floor and the `count` generated fighters of the fight of `seed`.
    fn draw(&self, seed: u64, count: u32) -> (Floor, Vec<CareerFighter>) {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let kind = ArenaKind::ALL[rng.random_range(0..ArenaKind::ALL.len())];
        let element = Element::ALL[rng.random_range(0..Element::ALL.len())];
        let floor = Floor { kind, element };
        let fighters = (0..count)
            .map(|_| CareerFighter::random(&mut rng, &self.data))
            .collect();
        (floor, fighters)
    }

    /// Plays `actions[i]` (below [`Environment::action_count`]) for fighter `i` until the
    /// next decision: 0 waits, 1 to 8 move (see `MOVES`), 9 and 10 move towards and away
    /// from the nearest opponent (see `RELATIVE_MOVES`), then each spell slot and last
    /// the auto attack cast on the nearest opponent, waiting without one or without a
    /// spell in the slot; `None` lets the utility AI decide. A
    /// fighter down or out ignores its action.
    ///
    /// # Panics
    /// If there is not one action per fighter.
    pub fn step(&mut self, actions: &[Option<usize>]) -> Step {
        let mut ais: Vec<Box<dyn CombatAi>> = (0..self.arena.fighters.len())
            .map(|i| match actions[i] {
                Some(a) => {
                    Box::new(Chosen(self.senses.action(&self.arena, i, a))) as Box<dyn CombatAi>
                }
                None => Box::new(UtilityAi),
            })
            .collect();
        let was_fighting: Vec<bool> = self
            .arena
            .fighters
            .iter()
            .map(Fighter::is_fighting)
            .collect();
        let log_start = self.arena.log.len();
        loop {
            tick(&mut self.arena, &mut ais);
            if self.is_done() || self.arena.tick.is_multiple_of(TICKS_PER_DECISION) {
                break;
            }
        }
        let over = self.arena.is_over();
        let weights = &self.data.learning;
        let rewards = (0..self.arena.fighters.len())
            .map(|i| {
                let me = &self.arena.fighters[i];
                let result = match (was_fighting[i], me.is_fighting()) {
                    (true, false) => -weights.win,
                    (_, true) if over => weights.win,
                    _ => 0.0,
                };
                weights.damage * self.damage_dealt(me.id, log_start) + result - weights.time_penalty
            })
            .collect();
        Step {
            observations: self.observations(),
            rewards,
            done: self.is_done(),
        }
    }

    /// Number of actions of each fighter: wait, the moves, then a cast per spell slot,
    /// the auto attack's last.
    #[must_use]
    pub fn action_count(&self) -> usize {
        self.senses.action_count()
    }

    /// Number of values of each fighter's observation.
    #[must_use]
    pub fn observation_size(&self) -> usize {
        self.senses.observation_size()
    }

    #[must_use]
    pub fn arena(&self) -> &Arena {
        &self.arena
    }

    fn is_done(&self) -> bool {
        self.arena.is_over() || self.arena.tick >= self.arena.max_ticks
    }

    /// Hit points `caster` took off since log entry `log_start`, each hit as a share of
    /// its target's maximum.
    fn damage_dealt(&self, caster: FighterId, log_start: usize) -> f64 {
        self.arena.log[log_start..]
            .iter()
            .filter_map(|event| match event.kind {
                EventKind::Cast {
                    caster: c,
                    target,
                    damage,
                    ..
                } if c == caster => {
                    let max = self.arena.fighter(target)?.stats.hp;
                    Some(ratio(damage, max))
                }
                _ => None,
            })
            .sum()
    }

    /// Each fighter's view of the fight (see [`Senses::observation`]).
    fn observations(&self) -> Vec<Vec<f64>> {
        (0..self.arena.fighters.len())
            .map(|i| self.senses.observation(&self.arena, i))
            .collect()
    }
}

impl Senses {
    /// The senses of a fighter of any class of `data`.
    #[must_use]
    pub fn of(data: &DesignData) -> Self {
        Self {
            max_spells: data
                .classes
                .iter()
                .flat_map(|c| (0..c.loadouts.len().max(1)).map(|l| c.spells_in(l).len()))
                .max()
                .unwrap_or(0),
            max_loadouts: data
                .classes
                .iter()
                .map(|c| c.loadouts.len().max(1))
                .max()
                .unwrap_or(1),
            class_count: data.classes.len(),
        }
    }

    /// Number of actions of each fighter: wait, the moves, then a cast per spell slot,
    /// the auto attack's last.
    #[must_use]
    pub fn action_count(self) -> usize {
        SPELL_ACTIONS + self.spell_slots()
    }

    /// Number of values of each fighter's observation.
    #[must_use]
    pub fn observation_size(self) -> usize {
        self.spells_start()
            + SPELL_VALUES * self.spell_slots()
            + 2 * OTHERS_SEEN * self.other_size()
    }

    /// One slot per spell, then the auto attack's.
    fn spell_slots(self) -> usize {
        self.max_spells + 1
    }

    /// Values of each other fighter seen.
    fn other_size(self) -> usize {
        OTHER_VALUES + self.max_loadouts + self.class_count
    }

    /// Where the spell slots start in an observation.
    fn spells_start(self) -> usize {
        OWN_VALUES + self.max_loadouts + self.class_count + ARENA_VALUES + MINES_SEEN * MINE_VALUES
    }

    /// The index in `me.spells` of the spell of `slot`: its class's spells in their
    /// slots, its auto attack in the last.
    fn spell_of_slot(self, me: &Fighter, slot: usize) -> Option<usize> {
        let class_spells = me.auto_attack.unwrap_or(me.spells.len());
        if slot == self.max_spells {
            me.auto_attack
        } else {
            (slot < class_spells).then_some(slot)
        }
    }

    /// The other fighters still in the fight, nearest first: opponents, then allies.
    fn others(arena: &Arena, i: usize) -> (Vec<&Fighter>, Vec<&Fighter>) {
        let me = &arena.fighters[i];
        let mut others: Vec<&Fighter> = arena
            .fighters
            .iter()
            .filter(|f| f.id != me.id && f.is_fighting())
            .collect();
        others.sort_by(|a, b| edge_distance(me, a).total_cmp(&edge_distance(me, b)));
        others.into_iter().partition(|f| !arena.allied(me.id, f.id))
    }

    /// The action of `index` (see [`Environment::step`]) for fighter `i` of `arena`.
    #[must_use]
    pub fn action(self, arena: &Arena, i: usize, index: usize) -> Action {
        match index {
            0 => Action::Wait,
            m if m <= MOVES.len() => Action::Move(MOVES[m - 1]),
            r if r < SPELL_ACTIONS => {
                let me = &arena.fighters[i];
                Self::others(arena, i)
                    .0
                    .first()
                    .map_or(Action::Wait, |target| {
                        Action::Move(if r == 1 + MOVES.len() {
                            path_direction(&arena.obstacles(me.id), me.position, target.position)
                        } else {
                            Vec2::new(
                                me.position.x - target.position.x,
                                me.position.y - target.position.y,
                            )
                        })
                    })
            }
            s => {
                let me = &arena.fighters[i];
                let spell = self.spell_of_slot(me, s - SPELL_ACTIONS);
                // A gathering spell is cast on oneself (`combat::ready_gather`).
                let target = match spell {
                    Some(spell) if me.spells[spell].gathers > 0 => Some(me.id),
                    _ => Self::others(arena, i).0.first().map(|t| t.id),
                };
                spell
                    .zip(target)
                    .map_or(Action::Wait, |(spell, target)| Action::Cast {
                        spell,
                        target,
                    })
            }
        }
    }

    /// Fighter `i`'s view of the fight, every value between -1 and 1 (see
    /// [`Senses::observation_size`]): its own state, loadout and class, the arena, its
    /// [`MINES_SEEN`] nearest mines, for each spell slot (the auto attack's last) whether
    /// it can cast, whether the nearest opponent is in reach and the cooldown left, then
    /// its [`OTHERS_SEEN`] nearest opponents and allies, an empty slot all 0.
    #[must_use]
    pub fn observation(self, arena: &Arena, i: usize) -> Vec<f64> {
        let me = &arena.fighters[i];
        let mut values = self.own_values(arena, me);
        values.extend(mine_values(arena, me));
        let (opponents, allies) = Self::others(arena, i);
        let nearest = opponents.first();
        let distance = nearest.map(|o| edge_distance(me, o));
        for slot in 0..self.spell_slots() {
            values.extend(self.spell_of_slot(me, slot).map_or([0.0; 3], |s| {
                let spell = &me.spells[s];
                // "In reach" for a gathering spell, without target, when there is something
                // to gather; for a pull, a net or a rush, when it would do something to
                // the target.
                let in_reach = if spell.gathers > 0 || spell.sets_up() || spell.rushes.is_some() {
                    nearest.is_some_and(|o| of_use(arena, me, s, o))
                } else {
                    distance.is_some_and(|d| d <= spell.reach)
                };
                [
                    flag(nearest.map_or_else(|| me.can_cast(s), |o| can_cast_on(arena, me, s, o))),
                    flag(in_reach),
                    ratio(me.cooldowns[s], spell.cooldown).min(1.0),
                ]
            }));
        }
        for seen in [opponents, allies] {
            for slot in 0..OTHERS_SEEN {
                match seen.get(slot) {
                    Some(other) => values.extend(self.other_values(arena, me, other)),
                    None => values.extend(vec![0.0; self.other_size()]),
                }
            }
        }
        values
    }

    /// The fighter's own state and class, then the arena.
    fn own_values(self, arena: &Arena, me: &Fighter) -> Vec<f64> {
        let condition = &me.condition;
        let traits = condition.personality;
        let mut values = vec![
            ratio(me.hp, me.stats.hp),
            gauge(me.mana),
            gauge(me.endurance),
            gauge(me.elements),
            me.position.x / arena.width,
            me.position.y / arena.height,
            flag(me.is_standing()),
            ratio(me.surrender_hp, me.stats.hp),
        ];
        // A standard duel's stats read as 0.5.
        values.extend(
            me.stats
                .to_array()
                .into_iter()
                .zip(STATS.to_array())
                .map(|(stat, standard)| ratio(stat, 2 * standard).min(1.0)),
        );
        values.extend([
            ratio(condition.form.value(), Form::MAX),
            ratio(condition.morale.value(), Morale::MAX),
        ]);
        values.extend([
            ratio(traits.boldness.value(), Personality::MAX),
            ratio(traits.ego.value(), Personality::MAX),
            flag(traits.temperament == Temperament::Berserker),
        ]);
        let mut injuries = [0.0; BODY_PARTS];
        for injury in &condition.injuries {
            let slot = &mut injuries[location_index(injury.location)];
            *slot = f64::max(*slot, severity_value(injury.severity));
        }
        values.extend(injuries);
        let mut bleeding = [0.0; BODY_PARTS];
        for part in bleeding_parts(me) {
            bleeding[location_index(part)] = 1.0;
        }
        values.extend(bleeding);
        values.push(
            condition
                .illness
                .map_or(0.0, |illness| match illness.level {
                    IllnessLevel::Mild => 1.0 / 3.0,
                    IllnessLevel::Moderate => 2.0 / 3.0,
                    IllnessLevel::Severe => 1.0,
                }),
        );
        values.extend([flag(me.refused.armour), ratio(me.ease, 100).min(1.0)]);
        values.extend(self.loadout_and_class_values(me));
        values.extend([
            (arena.width / ARENA_SCALE).min(1.0),
            (arena.height / ARENA_SCALE).min(1.0),
            ratio(arena.speed_percent, 100).min(1.0),
            1.0 - ratio(arena.tick, arena.max_ticks).min(1.0),
        ]);
        let offset = |p: &Pillar| Vec2::new(p.x - me.position.x, p.y - me.position.y);
        let pillar = arena
            .pillars
            .iter()
            .min_by(|a, b| offset(a).length().total_cmp(&offset(b).length()));
        values.extend(pillar.map_or([0.0; 3], |p| {
            [
                offset(p).x / arena.width,
                offset(p).y / arena.height,
                (p.radius / arena.width).min(1.0),
            ]
        }));
        values
    }

    /// What `me` sees of `other`: there, hit points, offset, distance, standing, share of
    /// its body parts bleeding, loadout, class.
    fn other_values(self, arena: &Arena, me: &Fighter, other: &Fighter) -> Vec<f64> {
        let (width, height) = (arena.width, arena.height);
        let diagonal = Vec2::new(width, height).length();
        let mut values = vec![
            1.0,
            ratio(other.hp, other.stats.hp),
            (other.position.x - me.position.x) / width,
            (other.position.y - me.position.y) / height,
            (edge_distance(me, other) / diagonal).min(1.0),
            flag(other.is_standing()),
            (count_f64(bleeding_parts(other).count()) / count_f64(BODY_PARTS)).min(1.0),
        ];
        values.extend(self.loadout_and_class_values(other));
        values
    }

    /// One flag per loadout, then one per class, set for the fighter's.
    fn loadout_and_class_values(self, fighter: &Fighter) -> Vec<f64> {
        let loadouts = (0..self.max_loadouts).map(|l| flag(fighter.loadout == l));
        let classes =
            (0..self.class_count).map(|c| flag(usize::try_from(fighter.class.0) == Ok(c)));
        loadouts.chain(classes).collect()
    }
}

/// The parts of `fighter`'s body bleeding.
fn bleeding_parts(fighter: &Fighter) -> impl Iterator<Item = Location> + '_ {
    fighter
        .effects
        .iter()
        .filter_map(|lasting| match lasting.effect {
            Effect::Bleeding { part, .. } => Some(part),
            _ => None,
        })
}

/// What `me` sees of its [`MINES_SEEN`] nearest mines on the floor, nearest first: there,
/// offset, armed, laid by itself; an empty slot all 0.
fn mine_values(arena: &Arena, me: &Fighter) -> Vec<f64> {
    let offset = |m: &Mine| Vec2::new(m.position.x - me.position.x, m.position.y - me.position.y);
    let mut mines: Vec<&Mine> = arena
        .mines
        .iter()
        .filter(|m| arena.tick < m.gone_at)
        .collect();
    mines.sort_by(|a, b| offset(a).length().total_cmp(&offset(b).length()));
    let mut values = Vec::with_capacity(MINES_SEEN * MINE_VALUES);
    for slot in 0..MINES_SEEN {
        values.extend(mines.get(slot).map_or([0.0; MINE_VALUES], |m| {
            [
                1.0,
                offset(m).x / arena.width,
                offset(m).y / arena.height,
                flag(arena.tick >= m.armed_at),
                flag(m.owner == me.id),
            ]
        }));
    }
    values
}

/// A small count as a float.
fn count_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

fn location_index(location: Location) -> usize {
    match location {
        Location::Head => 0,
        Location::Body => 1,
        Location::Arm(Side::Left) => 2,
        Location::Arm(Side::Right) => 3,
        Location::Leg(Side::Left) => 4,
        Location::Leg(Side::Right) => 5,
    }
}

/// From a light wound up to 1 for a lost limb; 0 is unhurt.
fn severity_value(severity: Severity) -> f64 {
    match severity {
        Severity::Light => 0.2,
        Severity::Medium => 0.4,
        Severity::Severe => 0.6,
        Severity::Permanent => 0.8,
        Severity::Lost => 1.0,
    }
}

fn ratio(value: u32, max: u32) -> f64 {
    if max == 0 {
        0.0
    } else {
        f64::from(value) / f64::from(max)
    }
}

fn gauge(gauge: Gauge) -> f64 {
    ratio(gauge.current, gauge.max)
}

fn flag(value: bool) -> f64 {
    if value { 1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each fighter casts a spell it can in reach, else moves towards the other.
    fn play(env: &mut Environment, seed: u64) -> (Vec<Step>, Arena) {
        let mut observations = env.reset(seed);
        let mut steps = Vec::new();
        loop {
            let actions: Vec<Option<usize>> = observations
                .iter()
                .map(|o| {
                    let start = env.senses.spells_start();
                    let spells = &o[start..start + SPELL_VALUES * env.senses.spell_slots()];
                    let cast = spells
                        .chunks(SPELL_VALUES)
                        .position(|s| s[..2] == [1.0, 1.0]);
                    // The nearest opponent's offset, after "there" and its hit points.
                    let offset = &o[start + spells.len() + 2..];
                    let towards = |k: &usize| {
                        let m = MOVES[*k];
                        (m.x * offset[0] + m.y * offset[1]) / m.length()
                    };
                    let closest = (0..MOVES.len()).max_by(|a, b| towards(a).total_cmp(&towards(b)));
                    Some(cast.map_or_else(|| 1 + closest.unwrap(), |s| SPELL_ACTIONS + s))
                })
                .collect();
            let step = env.step(&actions);
            observations.clone_from(&step.observations);
            let done = step.done;
            steps.push(step);
            if done {
                return (steps, env.arena().clone());
            }
        }
    }

    #[test]
    fn a_fight_ends_with_a_winner_rewarded() {
        let mut env = Environment::new(DesignData::load().unwrap());
        let (steps, arena) = play(&mut env, 2);
        let last = steps.last().unwrap();
        assert!(arena.is_over(), "the fighters closed in and fought");
        let winner = arena
            .fighters
            .iter()
            .position(Fighter::is_fighting)
            .unwrap();
        assert!(last.rewards[winner] > 0.5);
        assert!(last.rewards[1 - winner] < -0.5);
        for step in &steps {
            assert_eq!(step.observations.len(), 2);
            for o in &step.observations {
                assert_eq!(o.len(), env.observation_size());
                assert!(o.iter().all(|v| (-1.0..=1.0).contains(v)), "{o:?}");
            }
        }
    }

    #[test]
    fn waiting_out_the_clock_costs_both_fighters() {
        let mut env = Environment::new(DesignData::load().unwrap());
        env.reset(3);
        let penalty = env.data.learning.time_penalty;
        assert!(penalty > 0.0);
        loop {
            let step = env.step(&[Some(0), Some(0)]);
            assert_eq!(step.rewards, [-penalty, -penalty]);
            if step.done {
                break;
            }
        }
        assert!(!env.arena().is_over(), "a draw at the time limit");
    }

    #[test]
    fn a_melee_against_the_utility_ai_ends_and_punishes_each_fighter_out_once() {
        let mut env = Environment::new(DesignData::load().unwrap());
        let observations = env.reset_melee(4, 6);
        assert_eq!(observations.len(), 6);
        let mut actions = vec![None; 6];
        actions[0] = Some(0);
        let mut punished = [0; 6];
        loop {
            let step = env.step(&actions);
            for (i, reward) in step.rewards.iter().enumerate() {
                punished[i] += usize::from(*reward < -0.5);
            }
            if step.done {
                break;
            }
        }
        let arena = env.arena();
        assert!(arena.is_over(), "the utility AIs fought it out");
        for (fighter, punished) in arena.fighters.iter().zip(punished) {
            assert_eq!(punished, usize::from(!fighter.is_fighting()));
        }
    }

    #[test]
    fn same_seed_same_fight() {
        let mut env = Environment::new(DesignData::load().unwrap());
        let first = play(&mut env, 5);
        assert_eq!(first, play(&mut env, 5));
    }

    #[test]
    fn a_fighter_sees_its_wounds_its_bleeding_its_equipment_and_its_ally() {
        let mut env = Environment::new(DesignData::load().unwrap());
        env.reset(1);
        env.arena.fighters[1].loadout = 0;
        let mut ally = env.arena.fighters[1].clone();
        ally.id = FighterId(2);
        ally.loadout = 1;
        env.arena.fighters.push(ally);
        env.arena.pacts.push((FighterId(0), FighterId(2)));
        let me = &mut env.arena.fighters[0];
        me.refused.armour = true;
        me.ease = 40;
        me.loadout = 1;
        me.elements.max = 6;
        me.elements.current = 3;
        me.condition.injuries.push(crate::fighter::injury::Injury {
            location: Location::Arm(Side::Left),
            severity: Severity::Lost,
            weeks_left: 0,
        });
        me.effects.push(crate::fighter::Lasting {
            effect: Effect::Bleeding {
                part: Location::Head,
                source: FighterId(1),
            },
            ticks_left: 30,
        });
        let o = &env.observations()[0];
        assert_eq!(o.len(), env.observation_size());
        assert!((o[3] - 0.5).abs() < 1e-9, "half its elements");
        let injuries = 7 + 1 + STAT_COUNT + 2 + 3;
        assert_eq!(
            o[injuries..injuries + BODY_PARTS],
            [0.0, 0.0, 1.0, 0.0, 0.0, 0.0]
        );
        let bleeding = injuries + BODY_PARTS;
        assert_eq!(
            o[bleeding..bleeding + BODY_PARTS],
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(o[OWN_VALUES - 2..OWN_VALUES], [1.0, 0.4]);
        assert_eq!(o[OWN_VALUES..OWN_VALUES + 2], [0.0, 1.0], "second loadout");
        let seen = env.senses.other_size();
        let opponents = env.senses.spells_start() + SPELL_VALUES * env.senses.spell_slots();
        let allies = opponents + OTHERS_SEEN * seen;
        let there = |slot: usize| o[slot] > 0.5;
        assert!(there(opponents) && !there(opponents + seen), "one opponent");
        assert!(there(allies) && !there(allies + seen), "one ally");
        let loadout = |at: usize| &o[at + OTHER_VALUES..at + OTHER_VALUES + 2];
        assert_eq!(loadout(opponents), [1.0, 0.0]);
        assert_eq!(loadout(allies), [0.0, 1.0]);
        let by_ally = &env.observations()[2];
        assert!(
            (by_ally[allies + OTHER_VALUES - 1] - 1.0 / 6.0).abs() < 1e-9,
            "its ally sees one part of six bleeding"
        );
    }

    #[test]
    fn a_fighter_sees_the_nearest_mines_armed_or_not_and_whose() {
        let mut env = Environment::new(DesignData::load().unwrap());
        env.reset(1);
        let at = env.arena.fighters[0].position;
        let mine = |dx: f64, owner: u32, armed_at: u32| Mine {
            position: Vec2::new(at.x + dx, at.y),
            owner: FighterId(owner),
            spell: 2,
            armed_at,
            gone_at: env.arena.tick + 100,
        };
        env.arena.mines = vec![mine(3.0, 1, 0), mine(1.0, 0, 50), mine(5.0, 1, 0)];
        env.arena.mines.push(Mine {
            gone_at: env.arena.tick,
            ..mine(0.5, 1, 0)
        });
        let o = &env.observations()[0];
        let start = OWN_VALUES + env.senses.max_loadouts + env.senses.class_count + ARENA_VALUES;
        let seen = &o[start..start + MINES_SEEN * MINE_VALUES];
        let width = env.arena.width;
        let expected = [
            [1.0, 1.0 / width, 0.0, 0.0, 1.0],
            [1.0, 3.0 / width, 0.0, 1.0, 0.0],
            [1.0, 5.0 / width, 0.0, 1.0, 0.0],
            [0.0; MINE_VALUES],
        ];
        for (got, want) in seen.chunks(MINE_VALUES).zip(expected) {
            for (g, w) in got.iter().zip(want) {
                assert!((g - w).abs() < 1e-9, "{seen:?}");
            }
        }
    }

    #[test]
    fn the_relative_moves_go_towards_and_away_from_the_nearest_opponent() {
        let mut env = Environment::new(DesignData::load().unwrap());
        env.reset(1);
        env.arena.pillars.clear();
        let (me, them) = (
            env.arena.fighters[0].position,
            env.arena.fighters[1].position,
        );
        let towards = Vec2::new(them.x - me.x, them.y - me.y);
        let direction = |index| match env.senses.action(&env.arena, 0, index) {
            Action::Move(d) => {
                (d.x * towards.x + d.y * towards.y) / (d.length() * towards.length())
            }
            other => panic!("{other:?} is no move"),
        };
        assert!((direction(1 + MOVES.len()) - 1.0).abs() < 1e-9, "towards");
        assert!((direction(2 + MOVES.len()) + 1.0).abs() < 1e-9, "away");
        assert_eq!(SPELL_ACTIONS, 1 + MOVES.len() + RELATIVE_MOVES);
    }

    #[test]
    fn a_gathering_spell_is_cast_on_oneself_and_gathers() {
        let mut env = Environment::new(DesignData::load().unwrap());
        let gathering = |env: &Environment| {
            env.arena.fighters[0]
                .spells
                .iter()
                .position(|s| s.gathers > 0)
        };
        let seed = (0..1000)
            .find(|&seed| {
                env.reset(seed);
                gathering(&env).is_some()
            })
            .unwrap();
        env.reset(seed);
        let slot = gathering(&env).unwrap();
        let index = SPELL_ACTIONS + slot;
        assert_eq!(
            env.senses.action(&env.arena, 0, index),
            Action::Cast {
                spell: slot,
                target: FighterId(0)
            }
        );
        let o = &env.observations()[0];
        let at = env.senses.spells_start() + SPELL_VALUES * slot;
        assert_eq!(
            o[at..at + 2],
            [1.0, 1.0],
            "it can gather, and has something to"
        );
        env.step(&[Some(index), Some(0)]);
        assert!(env.arena.fighters[0].elements.current > 0, "it gathered");
    }

    #[test]
    fn a_pull_reads_as_in_reach_only_on_a_held_target_and_a_net_on_a_free_one() {
        use crate::fighter::{Effect, Lasting};

        let mut env = Environment::new(DesignData::load().unwrap());
        env.reset(1);
        env.arena.pillars.clear();
        env.arena.fighters[0].position = Vec2::new(1.0, 1.0);
        env.arena.fighters[1].position = Vec2::new(5.0, 1.0);
        let spell = &mut env.arena.fighters[0].spells[0];
        (spell.pulls, spell.reach) = (true, 8.0);
        (spell.gathers, spell.hold) = (0, None);
        let at = env.senses.spells_start() + 1;
        let in_reach = |env: &Environment| env.senses.observation(&env.arena, 0)[at];
        assert!(in_reach(&env) < 0.5);
        env.arena.fighters[1].effects.push(Lasting {
            effect: Effect::Trapped { damage_percent: 0 },
            ticks_left: 30,
        });
        assert!(in_reach(&env) > 0.5);
        // A net, the other way round: on a target nothing holds yet.
        let spell = &mut env.arena.fighters[0].spells[0];
        (spell.pulls, spell.power) = (false, 0);
        spell.hold = Some(crate::design_data::TrapData {
            ticks: 60,
            damage_percent: 0,
        });
        assert!(in_reach(&env) < 0.5);
        env.arena.fighters[1].effects.clear();
        assert!(in_reach(&env) > 0.5);
    }

    #[test]
    fn the_last_action_strikes_with_the_auto_attack() {
        let mut env = Environment::new(DesignData::load().unwrap());
        env.reset(1);
        let senses = env.senses;
        let auto = env.arena.fighters[0].auto_attack.expect("an auto attack");
        let last = senses.action_count() - 1;
        let target = FighterId(1);
        assert_eq!(
            senses.action(&env.arena, 0, last),
            Action::Cast {
                spell: auto,
                target
            }
        );
        assert_eq!(
            senses.action(&env.arena, 0, SPELL_ACTIONS),
            Action::Cast { spell: 0, target }
        );
        env.arena.fighters[0].auto_attack = None;
        env.arena.fighters[0].spells.truncate(auto);
        assert_eq!(senses.action(&env.arena, 0, last), Action::Wait);
    }
}
