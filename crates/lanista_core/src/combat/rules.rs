//! Combat rules from `data/combat.ron`, arena layouts and the mines laid in a fight.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Vec2;
use crate::design_data::SpellData;
use crate::fighter::FighterId;
use crate::fighter::injury::{Location, LocationWeights};
use crate::melee::MeleeRules;

/// Combat rules, from `data/combat.ron`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatRules {
    pub accuracy: AccuracyRules,
    pub stun: StunRules,
    pub cut: CutRules,
    pub pierce: PierceRules,
    /// Where a hit lands: relative chances of the head, the body, an arm and a leg.
    pub hits: LocationWeights,
    pub bleed: BleedRules,
    pub mines: MineRules,
    /// Percentage of its speed a fighter running for the door walks at (`Arena::door`).
    pub flee_speed_percent: u32,
    /// Chance, in percent, that a blow bringing a fighter on the run to 0 HP kills it;
    /// else it is struck down, out of the fight alive (`Arena::flee_lethal_percent`).
    pub flee_lethal_percent: u32,
    /// Each weapon type's auto attack, by key: what a fighter strikes with once none of
    /// its spells is both affordable and of use (`can_cast_on`, `ClassData::weapon`).
    pub weapons: BTreeMap<String, SpellData>,
    pub arenas: ArenaLayouts,
    pub melee: MeleeRules,
}

/// What a colosseum's arena does to the fight (see [`ArenaLayout`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ArenaKind {
    /// Slows everyone.
    Sand,
    /// Pillars block ranged spells and the way.
    Pillars,
    /// A small floor, where melee fighters close in fast.
    Narrow,
}

impl ArenaKind {
    pub const ALL: [Self; 3] = [Self::Sand, Self::Pillars, Self::Narrow];
}

/// What a fighter may gather from an arena's floor and throw (`SpellData::thrown`):
/// each continent's own (`colosseum::WorldRules::elements`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Element {
    Sand,
    Stone,
    Obsidian,
    Kelp,
    Jade,
}

impl Element {
    pub const ALL: [Self; 5] = [
        Self::Sand,
        Self::Stone,
        Self::Obsidian,
        Self::Kelp,
        Self::Jade,
    ];
}

/// Where a fight is played: its arena kind, and the element of its floor, its
/// colosseum's continent's (`colosseum::WorldRules::floor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Floor {
    pub kind: ArenaKind,
    pub element: Element,
}

impl Floor {
    #[must_use]
    pub const fn new(kind: ArenaKind, element: Element) -> Self {
        Self { kind, element }
    }
}

/// A round pillar: fighters walk around it, and ranged spells do not go through it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pillar {
    /// Center, in meters.
    pub x: f64,
    pub y: f64,
    /// In meters.
    pub radius: f64,
}

/// The floor of an arena kind, from `data/combat.ron`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaLayout {
    /// In meters.
    pub width: f64,
    pub height: f64,
    /// Percentage of their speed fighters walk at.
    pub speed_percent: u32,
    pub pillars: Vec<Pillar>,
    /// The way out, on a wall, in meters.
    pub door: Vec2,
}

/// The floor of each arena kind.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaLayouts {
    pub sand: ArenaLayout,
    pub pillars: ArenaLayout,
    pub narrow: ArenaLayout,
}

impl ArenaLayouts {
    #[must_use]
    pub fn get(&self, kind: ArenaKind) -> &ArenaLayout {
        match kind {
            ArenaKind::Sand => &self.sand,
            ArenaKind::Pillars => &self.pillars,
            ArenaKind::Narrow => &self.narrow,
        }
    }
}

/// How a hit may stun its target (see [`stun_chance`]), and how a stunned fighter gets
/// back up (see [`rise_percent`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StunRules {
    /// Chance a blunt hit stuns, in hundredths of a percent per tenth of the target's
    /// max HP it takes.
    pub blunt_hundredths: u32,
    /// The same for a cutting hit; a neutral one never stuns.
    pub cutting_hundredths: u32,
    /// Each injury to the target's head, after-effect included, raises the chance by
    /// this percentage of it.
    pub head_injury_percent: u32,
    /// Ticks a stunned fighter stays down; its opponents wait for it.
    pub ticks: u32,
    /// Chance to get back up, in percent, from boldness 0 to boldness 100.
    pub rise_percent_most_timid: u32,
    pub rise_percent_boldest: u32,
    /// Taken off that chance for every stun after the first in the same fight.
    pub rise_percent_lost_per_stun: u32,
}

impl StunRules {
    /// No hit ever stuns.
    pub const NEVER: Self = Self {
        blunt_hundredths: 0,
        cutting_hundredths: 0,
        head_injury_percent: 0,
        ticks: 0,
        rise_percent_most_timid: 100,
        rise_percent_boldest: 100,
        rise_percent_lost_per_stun: 0,
    };
}

/// How a cutting hit may sever a limb or the head (see [`severed_part`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutRules {
    /// Chance a cutting hit on a limb the target survives standing severs it, in
    /// hundredths of a percent per tenth of the target's max HP the hit takes.
    pub limb_hundredths: u32,
    /// The same for a cutting hit on the head: the target dies.
    pub head_hundredths: u32,
    /// Chance, in percent, that a cutting hit on the head bringing its target to 0 HP
    /// takes it off: a fatal blow nobody survives.
    pub fatal_head_percent: u32,
}

impl CutRules {
    /// No hit ever severs anything.
    pub const NEVER: Self = Self {
        limb_hundredths: 0,
        head_hundredths: 0,
        fatal_head_percent: 0,
    };
}

/// How a piercing hit goes through its target's defense (`Fighter::stats_against`), and
/// may paralyse it (see [`paralyse_chance`](super::paralyse_chance)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PierceRules {
    /// Percentage of its target's defense a piercing hit ignores.
    pub defense_ignored_percent: u32,
    /// Chance a piercing hit paralyses, in hundredths of a percent per tenth of the
    /// target's max HP it takes.
    pub paralyse_hundredths: u32,
    /// Ticks a paralysed fighter neither acts nor moves; it may still be hit.
    pub ticks: u32,
}

impl PierceRules {
    /// A piercing hit is like a neutral one.
    pub const NEVER: Self = Self {
        defense_ignored_percent: 0,
        paralyse_hundredths: 0,
        ticks: 0,
    };
}

/// How a part bleeds once a hit made it (`SpellData::bleed_percent`): each second for
/// its part's seconds, it takes `hp_percent_per_second` of the fighter's max HP, at
/// least 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BleedRules {
    pub hp_percent_per_second: u32,
    pub head_seconds: u32,
    pub body_seconds: u32,
    pub arm_seconds: u32,
    pub leg_seconds: u32,
}

impl BleedRules {
    /// Nothing ever bleeds.
    pub const NEVER: Self = Self {
        hp_percent_per_second: 0,
        head_seconds: 0,
        body_seconds: 0,
        arm_seconds: 0,
        leg_seconds: 0,
    };

    /// How long `part` bleeds, in seconds.
    #[must_use]
    pub fn seconds(&self, part: Location) -> u32 {
        match part {
            Location::Head => self.head_seconds,
            Location::Body => self.body_seconds,
            Location::Arm(_) => self.arm_seconds,
            Location::Leg(_) => self.leg_seconds,
        }
    }
}

/// How a mine laid by a spell (`SpellData::mine`) waits, lasts and blasts, from
/// `data/combat.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineRules {
    /// Ticks from its fall until it blasts under whoever touches it.
    pub arm_ticks: u32,
    /// Ticks from its fall until it is gone, blasted or not.
    pub life_ticks: u32,
    /// In meters: a fighter touching it once armed sets it off.
    pub radius: f64,
    /// It hits every fighter whose center is this close, in meters.
    pub blast_radius: f64,
    /// A fighter's mines on the floor at once: a new one takes the oldest's place.
    pub max_per_fighter: usize,
}

impl MineRules {
    /// A mine is gone as soon as it is laid.
    pub const NEVER: Self = Self {
        arm_ticks: 0,
        life_ticks: 0,
        radius: 0.0,
        blast_radius: 0.0,
        max_per_fighter: 0,
    };
}

/// A mine on the floor, seen by everyone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mine {
    pub position: Vec2,
    /// Who laid it, with which of its spells: the blast hits with that spell.
    pub owner: FighterId,
    pub spell: usize,
    /// Tick from which it blasts under whoever touches it.
    pub armed_at: u32,
    /// Tick it is gone at.
    pub gone_at: u32,
}

/// What a spell hits with: a blunt blow stuns more often than a cutting one, a cutting
/// one may sever a limb or the head, a piercing one ignores a part of the defense and may
/// paralyse, a neutral one (spells without an element yet) does none of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum DamageKind {
    Blunt,
    Cutting,
    Piercing,
    Neutral,
}

/// Chance that an attack hits, from the attacker's accuracy against the target's speed
/// (see [`hit_percent`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccuracyRules {
    /// Chance to hit, in percent, when the attacker's accuracy equals the target's speed.
    pub even_percent: u32,
    /// Lowest and highest chance to hit, in percent.
    pub min_percent: u32,
    pub max_percent: u32,
}

impl AccuracyRules {
    /// Every attack hits.
    pub const ALWAYS: Self = Self {
        even_percent: 100,
        min_percent: 100,
        max_percent: 100,
    };
}
