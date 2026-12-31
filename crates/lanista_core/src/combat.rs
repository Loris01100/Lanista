use rand::RngExt;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;
use serde::Deserialize;

use crate::ai::{Action, CombatAi};
use crate::design_data::TrapData;
use crate::fighter::injury::{Location, LocationWeights};
use crate::fighter::{Effect, Fighter, FighterId, Lasting, percent_of};
use crate::log::{Event, EventKind};
use crate::melee::{EliminationRules, PactRules, eliminate, update_pacts};

mod formulas;
mod movement;
mod rules;
mod spells;

pub(crate) use formulas::rush_looks_clear;
pub use formulas::{
    Range, THREAT_MARGIN, can_cast_on, damage, edge_distance, hit_percent, longest_reach, of_use,
    paralyse_chance, path_direction, pulled_to, rise_percent, rushed_to, severed_limb, severs,
    shot_blocked, spell_blocked, spell_damage, spell_hit_percent, stun_chance,
};
use movement::{escape, keep_inside, move_fighters, run_for_the_door, separate};
pub use rules::{
    AccuracyRules, ArenaKind, ArenaLayout, ArenaLayouts, BleedRules, CombatRules, CutRules,
    DamageKind, Element, Floor, Mine, MineRules, PierceRules, Pillar, StunRules,
};
pub(crate) use spells::shuffle;
use spells::{blast_mines, cast_spells};

pub const TICKS_PER_SECOND: u32 = 30;
/// Duration of a tick, in seconds.
pub const DT: f64 = 1.0 / TICKS_PER_SECOND as f64;
/// The AIs decide every 6 ticks, 5 times per second.
pub const TICKS_PER_DECISION: u32 = 6;
// ponytail: same radius and speed scale for everyone, move to `data/` when classes are loaded.
/// Fighter radius, in meters.
pub const RADIUS: f64 = 0.5;
/// Meters per second per point of speed.
pub const METERS_PER_SPEED: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub fn length(self) -> f64 {
        libm::sqrt(self.x * self.x + self.y * self.y)
    }
}

/// A fight in progress. `FighterId(i)` is the fighter at index `i` of `fighters`.
/// The floor spans `0..width` × `0..height`, in meters.
#[derive(Debug, Clone, PartialEq)]
pub struct Arena {
    pub width: f64,
    pub height: f64,
    /// Ticks elapsed since the start of the fight.
    pub tick: u32,
    pub fighters: Vec<Fighter>,
    /// Replaying the fight with this seed gives the same fight.
    pub seed: u64,
    /// The fight's only source of randomness, created from `seed`.
    pub rng: ChaCha8Rng,
    /// What happened, in order.
    pub log: Vec<Event>,
    /// How often attacks hit; always, unless set with [`Arena::with_accuracy`].
    pub accuracy: AccuracyRules,
    /// How hits stun; never, unless set with [`Arena::with_rules`].
    pub stun: StunRules,
    /// How cutting hits sever; never, unless set with [`Arena::with_rules`].
    pub cut: CutRules,
    /// How piercing hits ignore defenses and paralyse; never, unless set with
    /// [`Arena::with_rules`].
    pub pierce: PierceRules,
    /// Where hits land; none is drawn, unless set with [`Arena::with_rules`].
    pub hits: Option<LocationWeights>,
    /// How long and how much a part hit bleeds; never, unless set with
    /// [`Arena::with_rules`].
    pub bleed: BleedRules,
    /// Percentage of their speed fighters walk at: 100, unless set with
    /// [`Arena::with_layout`].
    pub speed_percent: u32,
    /// What stands on the floor; nothing, unless set with [`Arena::with_layout`].
    pub pillars: Vec<Pillar>,
    /// What the floor offers to gather (`SpellData::gathers`); nothing, unless set with
    /// [`Arena::with_layout`].
    pub element: Option<Element>,
    /// The way out, on a wall, with its twin on the opposite wall (`Arena::doors`): a
    /// fighter giving up must reach one to be out of the fight, and runs for the nearest
    /// meanwhile (`Fighter::fleeing`). None, unless set with [`Arena::with_layout`]: a
    /// fighter then gives up on the spot.
    pub door: Option<Vec2>,
    /// Percentage of its speed a fighter running for the door walks at: 100, unless set
    /// with [`Arena::with_rules`].
    pub flee_speed_percent: u32,
    /// Chance, in percent, that a blow bringing a fighter on the run to 0 HP kills it
    /// (`wound`): 100, unless set with [`Arena::with_rules`].
    pub flee_lethal_percent: u32,
    /// How mines wait, last and blast; laid mines vanish at once, unless set with
    /// [`Arena::with_rules`].
    pub mine_rules: MineRules,
    /// The mines on the floor, oldest first.
    pub mines: Vec<Mine>,
    /// How fighters make and break pacts; never, unless set with [`Arena::with_pacts`].
    pub pact_rules: PactRules,
    /// The pairs of allies, who do not aim at each other; each fighter has one at most.
    pub pacts: Vec<(FighterId, FighterId)>,
    /// Who goes for whom first, hunter then prey: in a melee, a rival club's fighters
    /// after the player's.
    pub hunts: Vec<(FighterId, FighterId)>,
    /// Points added to the chance that two fighters make a pact, whichever way round:
    /// in a melee, the player's fighters and those of a club by its standing.
    pub pact_points: Vec<(FighterId, FighterId, i32)>,
    /// Who is put out for dealing too little damage, and when; nobody, unless set with
    /// [`Arena::with_elimination`].
    pub elimination: EliminationRules,
    /// Ticks the fight lasts at most: a duel's minute (`duel::MAX_TICKS`), unless set
    /// with [`Arena::with_max_ticks`].
    pub max_ticks: u32,
    /// Tick of the last blow that took HP from a fighter (`wound`), 0 before the first:
    /// how long the fighters have kept out of each other's way (`ai::STANDOFF_TICKS`).
    pub last_blow: u32,
}

impl Arena {
    #[must_use]
    pub fn new(width: f64, height: f64, fighters: Vec<Fighter>, seed: u64) -> Self {
        Self {
            width,
            height,
            tick: 0,
            fighters,
            seed,
            rng: ChaCha8Rng::seed_from_u64(seed),
            log: Vec::new(),
            accuracy: AccuracyRules::ALWAYS,
            stun: StunRules::NEVER,
            cut: CutRules::NEVER,
            pierce: PierceRules::NEVER,
            hits: None,
            bleed: BleedRules::NEVER,
            speed_percent: 100,
            pillars: Vec::new(),
            element: None,
            door: None,
            flee_speed_percent: 100,
            flee_lethal_percent: 100,
            mine_rules: MineRules::NEVER,
            mines: Vec::new(),
            pact_rules: PactRules::NEVER,
            pacts: Vec::new(),
            hunts: Vec::new(),
            pact_points: Vec::new(),
            elimination: EliminationRules::NEVER,
            max_ticks: crate::duel::MAX_TICKS,
            last_blow: 0,
        }
    }

    /// This arena, whose fight lasts at most `ticks`: a melee.
    #[must_use]
    pub fn with_max_ticks(mut self, ticks: u32) -> Self {
        self.max_ticks = ticks;
        self
    }

    /// This arena, where attacks hit following `rules`.
    #[must_use]
    pub fn with_accuracy(mut self, rules: AccuracyRules) -> Self {
        self.accuracy = rules;
        self
    }

    /// This arena, where attacks hit, land, stun, sever and pierce following `rules`, as in real
    /// fights.
    #[must_use]
    pub fn with_rules(mut self, rules: &CombatRules) -> Self {
        self.accuracy = rules.accuracy;
        self.stun = rules.stun;
        self.cut = rules.cut;
        self.pierce = rules.pierce;
        self.hits = Some(rules.hits);
        self.bleed = rules.bleed;
        self.mine_rules = rules.mines;
        self.flee_speed_percent = rules.flee_speed_percent;
        self.flee_lethal_percent = rules.flee_lethal_percent;
        self
    }

    /// This arena, where fighters make and break pacts following `rules`: a melee.
    #[must_use]
    pub fn with_pacts(mut self, rules: PactRules) -> Self {
        self.pact_rules = rules;
        self
    }

    /// This arena, where those who deal the least damage are put out at each check,
    /// following `rules`: a melee.
    #[must_use]
    pub fn with_elimination(mut self, rules: EliminationRules) -> Self {
        self.elimination = rules;
        self
    }

    /// The lowest and the highest center a fighter may stand at, inside the walls.
    #[must_use]
    pub fn reachable(&self) -> (Vec2, Vec2) {
        (
            Vec2::new(RADIUS, RADIUS),
            Vec2::new(self.width - RADIUS, self.height - RADIUS),
        )
    }

    /// Whether `a` and `b` are allies.
    #[must_use]
    pub fn allied(&self, a: FighterId, b: FighterId) -> bool {
        self.pacts
            .iter()
            .any(|&pact| pact == (a, b) || pact == (b, a))
    }

    /// The ways out: the door and its twin, mirrored through the middle of the floor.
    #[must_use]
    pub fn doors(&self) -> Vec<Vec2> {
        self.door
            .into_iter()
            .flat_map(|d| [d, Vec2::new(self.width - d.x, self.height - d.y)])
            .collect()
    }

    /// This arena on `layout`'s floor: its size, its pillars, its door, its ground
    /// slowing fighters down to its speed percentage, and `element` to gather, which the
    /// fighters' throwing spells now hit with (`SpellData::thrown`).
    #[must_use]
    pub fn with_layout(mut self, layout: &ArenaLayout, element: Element) -> Self {
        self.width = layout.width;
        self.height = layout.height;
        self.speed_percent = layout.speed_percent;
        self.pillars.clone_from(&layout.pillars);
        self.element = Some(element);
        self.door = Some(layout.door);
        for spell in self.fighters.iter_mut().flat_map(|f| &mut f.spells) {
            if let Some(thrown) = spell.thrown.get(&element) {
                spell.power = thrown.power;
                spell.damage_kind = thrown.damage_kind;
                spell.accuracy_drop = thrown.accuracy_drop;
                spell.bleed_percent = thrown.bleed_percent;
                spell.poison = thrown.poison;
                spell.hold = thrown.hold;
                spell.ignores_shield = thrown.ignores_shield;
            }
        }
        self
    }

    /// What `fighter` walks around: the pillars, and the mines on the floor it sees,
    /// armed or not: all but the traps of others (`Arena::sees`).
    #[must_use]
    pub fn obstacles(&self, fighter: FighterId) -> Vec<Pillar> {
        let mines = self
            .mines
            .iter()
            .filter(|m| self.sees(fighter, m))
            .map(|m| Pillar {
                x: m.position.x,
                y: m.position.y,
                radius: self.mine_rules.radius,
            });
        self.pillars.iter().copied().chain(mines).collect()
    }

    /// Whether `fighter` sees `mine`: everyone sees a mine, only its layer a trap
    /// (`SpellData::trap`).
    #[must_use]
    pub fn sees(&self, fighter: FighterId, mine: &Mine) -> bool {
        mine.owner == fighter || self.trap_of(mine).is_none()
    }

    /// What `mine` does to the fighter it catches, if it is a trap.
    #[must_use]
    pub fn trap_of(&self, mine: &Mine) -> Option<TrapData> {
        self.fighter(mine.owner)
            .and_then(|o| o.spells.get(mine.spell))
            .and_then(|s| s.trap)
    }

    /// At most one fighter still fighting: the others are dead, gave up, were knocked
    /// out or lost a limb.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.fighters.iter().filter(|f| f.is_fighting()).count() <= 1
    }

    #[must_use]
    pub fn fighter(&self, id: FighterId) -> Option<&Fighter> {
        self.fighters.get(usize::try_from(id.0).ok()?)
    }
}

/// Advances the fight by one tick. `ais[i]` controls `fighters[i]`.
///
/// # Panics
/// If there is not exactly one AI per fighter.
pub fn tick(arena: &mut Arena, ais: &mut [Box<dyn CombatAi>]) {
    assert_eq!(arena.fighters.len(), ais.len(), "one AI per fighter");
    come_round(arena);
    if arena.tick.is_multiple_of(TICKS_PER_DECISION) {
        update_pacts(arena);
        for (i, ai) in ais.iter_mut().enumerate() {
            let fighter = &arena.fighters[i];
            if fighter.is_free() && !fighter.fleeing {
                let action = ai.decide(arena, fighter.id);
                arena.fighters[i].action = action;
            }
        }
    }
    run_for_the_door(arena);
    cool_down(arena);
    recover(arena);
    wear_off(arena);
    move_fighters(arena);
    separate(arena);
    keep_inside(arena);
    escape(arena);
    blast_mines(arena);
    cast_spells(arena);
    eliminate(arena);
    arena.tick += 1;
}

/// Plays ticks until the fight is over or `max_ticks` ticks have passed in total.
pub fn run(arena: &mut Arena, ais: &mut [Box<dyn CombatAi>], max_ticks: u32) {
    while !arena.is_over() && arena.tick < max_ticks {
        tick(arena, ais);
    }
}

/// Counts down the ticks of every fighter down: at the last one, it gets back up with
/// [`rise_percent`], drawn only below 100, or is knocked out of the fight.
fn come_round(arena: &mut Arena) {
    for f in &mut arena.fighters {
        if !f.is_fighting() || f.stunned_ticks == 0 {
            continue;
        }
        f.stunned_ticks -= 1;
        if f.stunned_ticks > 0 {
            continue;
        }
        let chance = rise_percent(f, &arena.stun);
        let rises = chance >= 100 || arena.rng.random_range(0..100) < chance;
        f.knocked_out = !rises;
        let fighter = f.id;
        arena.log.push(Event {
            tick: arena.tick,
            kind: if rises {
                EventKind::Rise { fighter }
            } else {
                EventKind::KnockedOut { fighter }
            },
        });
    }
}

/// At the end of each second, every fighter still in the fight recovers mana and
/// endurance: none is left without a spell for long.
fn recover(arena: &mut Arena) {
    if arena.tick == 0 || !arena.tick.is_multiple_of(TICKS_PER_SECOND) {
        return;
    }
    for f in arena.fighters.iter_mut().filter(|f| f.is_fighting()) {
        f.mana.recover();
        f.endurance.recover();
    }
}

fn cool_down(arena: &mut Arena) {
    for f in &mut arena.fighters {
        for c in &mut f.cooldowns {
            *c = c.saturating_sub(1);
        }
    }
}

/// Counts down the effects on every fighter still in the fight, which wear off at 0, a
/// trap letting its fighter go (`EventKind::Freed`). A bleeding part takes `BleedRules::hp_percent_per_second` of the fighter's max HP, a
/// poison its own `hp_percent`, at least 1, at the end of each of its seconds, as damage
/// its source dealt: it may die or give up.
fn wear_off(arena: &mut Arena) {
    let bleed_percent = arena.bleed.hp_percent_per_second;
    for t in 0..arena.fighters.len() {
        let f = &mut arena.fighters[t];
        if !f.is_fighting() {
            continue;
        }
        let mut bled = Vec::new();
        let mut freed = false;
        for lasting in &mut f.effects {
            lasting.ticks_left = lasting.ticks_left.saturating_sub(1);
            let second = lasting.ticks_left.is_multiple_of(TICKS_PER_SECOND);
            match lasting.effect {
                Effect::Bleeding { part, source } if second => {
                    bled.push((Some(part), source, bleed_percent));
                }
                Effect::Poisoned { source, hp_percent } if second => {
                    bled.push((None, source, hp_percent));
                }
                Effect::Bleeding { .. }
                | Effect::Poisoned { .. }
                | Effect::Blinded { .. }
                | Effect::Trapped { .. }
                | Effect::Paralysed => {}
            }
            freed |= matches!(lasting.effect, Effect::Trapped { .. }) && lasting.ticks_left == 0;
        }
        f.effects.retain(|l| l.ticks_left > 0);
        if freed {
            let fighter = f.id;
            arena.log.push(Event {
                tick: arena.tick,
                kind: EventKind::Freed { fighter },
            });
        }
        for (part, source, percent) in bled {
            let f = &mut arena.fighters[t];
            if !f.is_fighting() {
                break;
            }
            let amount = percent_of(f.stats.hp, percent).max(1);
            let (damage, down) = wound(arena, t, amount);
            let f = &arena.fighters[t];
            let (fighter, died) = (f.id, !f.is_alive());
            let gave_up = if down {
                Some(EventKind::Surrender { fighter })
            } else {
                give_up(arena, t)
            };
            if let Some(s) = usize::try_from(source.0)
                .ok()
                .and_then(|s| arena.fighters.get_mut(s))
            {
                s.round_damage = s.round_damage.saturating_add(damage);
            }
            let tick = arena.tick;
            let mut log = |kind| arena.log.push(Event { tick, kind });
            log(match part {
                Some(part) => EventKind::Bled {
                    fighter,
                    source,
                    part,
                    damage,
                },
                None => EventKind::Poisoned {
                    fighter,
                    source,
                    damage,
                },
            });
            if died {
                log(EventKind::Death { fighter });
            } else if let Some(kind) = gave_up {
                log(kind);
            }
        }
    }
}

/// Takes `amount` HP off fighter `t` (`Fighter::take_damage`), but a blow that would
/// bring a fighter on the run to 0 HP kills it only with `Arena::flee_lethal_percent`,
/// drawn only below 100: else it is struck down at 1 HP, out of the fight alive, given
/// up. The HP taken, and whether it was struck down.
fn wound(arena: &mut Arena, t: usize, amount: u32) -> (u32, bool) {
    let lethal = arena.flee_lethal_percent;
    let f = &arena.fighters[t];
    let down = f.fleeing
        && f.is_fighting()
        && amount >= f.hp
        && lethal < 100
        && arena.rng.random_range(0..100) >= lethal;
    let f = &mut arena.fighters[t];
    let hp_before = f.hp;
    if down {
        f.hp = 1;
        f.fleeing = false;
        f.surrendered = true;
        f.action = Action::Wait;
    } else {
        f.take_damage(amount);
    }
    let damage = hp_before - f.hp;
    if damage > 0 {
        arena.last_blow = arena.tick;
    }
    (damage, down)
}

/// The effects of a hit on the target: struck down on the run (`down`, see `wound`), it
/// is out, given up, and nothing else follows; else a cut on its head may sever it,
/// killing, or on a limb, taking it out of the fight alive (`severs`, for sure if
/// `sure`); it dies at 0 HP, gives up at its surrender threshold, or else may be
/// stunned with `stun_chance`, at `stun_percent` of it, or paralysed with
/// `paralyse_chance`, drawn only above 0.
fn strike(
    arena: &mut Arena,
    (target, t): (FighterId, usize),
    (damage, sure, down): (u32, bool, bool),
    (kind, stun_percent): (DamageKind, u32),
    cut: Option<Location>,
) {
    if down {
        arena.log.push(Event {
            tick: arena.tick,
            kind: EventKind::Surrender { fighter: target },
        });
        return;
    }
    let defender = &mut arena.fighters[t];
    let severed =
        cut.filter(|&part| severs(&mut arena.rng, (damage, sure), defender, part, &arena.cut));
    if let Some(part) = severed {
        defender.severed = Some(part);
        defender.action = Action::Wait;
        if part == Location::Head {
            defender.hp = 0;
            defender.surrendered = false;
        }
    }
    let died = !defender.is_alive();
    let surrendered = defender.surrendered;
    let (chance, paralysing) = if died || surrendered || severed.is_some() {
        (0, 0)
    } else {
        (
            stun_chance(damage, (kind, stun_percent), defender, &arena.stun),
            paralyse_chance(damage, kind, defender, &arena.pierce),
        )
    };
    let stunned = chance > 0 && arena.rng.random_range(0..10_000) < chance;
    if stunned {
        defender.stunned_ticks = arena.stun.ticks.max(1);
        defender.stuns += 1;
        defender.action = Action::Wait;
    }
    let paralysed = paralysing > 0 && arena.rng.random_range(0..10_000) < paralysing;
    if paralysed {
        defender.effects.push(Lasting {
            effect: Effect::Paralysed,
            ticks_left: arena.pierce.ticks.max(1),
        });
        defender.action = Action::Wait;
    }
    let gave_up = if died { None } else { give_up(arena, t) };
    let tick = arena.tick;
    let mut log = |kind| arena.log.push(Event { tick, kind });
    if let Some(part) = severed {
        log(EventKind::Sever {
            fighter: target,
            part,
        });
    }
    if died {
        log(EventKind::Death { fighter: target });
    } else if let Some(kind) = gave_up {
        log(kind);
    } else if stunned {
        log(EventKind::Stun { fighter: target });
    } else if paralysed {
        log(EventKind::Afflicted {
            fighter: target,
            effect: Effect::Paralysed,
        });
    }
}

/// What fighter `t` giving up on the hit just taken does, if it just reached its
/// surrender threshold: out on the spot (`Surrender`), or, in an arena with a door, on
/// the run for it (`Flee`), still in the fight.
fn give_up(arena: &mut Arena, t: usize) -> Option<EventKind> {
    let f = &mut arena.fighters[t];
    if !f.surrendered || f.fleeing {
        return None;
    }
    let fighter = f.id;
    if arena.door.is_none() || f.severed.is_some() {
        return Some(EventKind::Surrender { fighter });
    }
    f.surrendered = false;
    f.fleeing = true;
    f.action = Action::Wait;
    Some(EventKind::Flee { fighter })
}

#[cfg(test)]
mod tests;
