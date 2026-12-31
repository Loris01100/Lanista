//! Classes, their loadouts and spells, as `data/classes.ron` describes them.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::combat::{DamageKind, Element, Range};
use crate::fighter::equipment::OffHand;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassData {
    /// Names it in the language files (`class-<key>`) and the tools.
    pub key: String,
    pub max_mana: u32,
    pub max_endurance: u32,
    /// Mana, then endurance, recovered each second of a fight.
    pub mana_per_second: u32,
    pub endurance_per_second: u32,
    /// Elements of the floor it carries at most (`SpellData::gathers`); none if left out.
    #[serde(default)]
    pub max_elements: u32,
    /// The spells of the first and third slots; the second comes from the loadout.
    pub spells: Vec<SpellData>,
    /// Its loadouts, two for each class; none for a class built by hand.
    pub loadouts: Vec<LoadoutData>,
}

/// One of a class's equipments, chosen for each fighter.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoadoutData {
    /// Names it in the language files (`loadout-<key>`).
    pub key: String,
    /// Its weapon type, a key of `weapons` in `data/combat.ron`.
    pub weapon: String,
    pub off_hand: OffHand,
    /// The spell of the second slot; none if left out, for a class whose loadouts share
    /// all its spells.
    #[serde(default)]
    pub spell: Option<SpellData>,
    /// Mines each of the fighter's mine spells lays per cast (`SpellData::blows`); 1 if
    /// left out.
    #[serde(default = "one")]
    pub mines_per_cast: u32,
    /// Percentage of its speed the fighter keeps in it (a heavy bow slows it down); 100
    /// if left out.
    #[serde(default = "full")]
    pub speed_percent: u32,
    /// Percentages of the power and the cooldown of its shots, the ranged spells that
    /// hit, auto attack included (`LoadoutData::shot`); 100 if left out.
    #[serde(default = "full")]
    pub shot_power_percent: u32,
    #[serde(default = "full")]
    pub shot_cooldown_percent: u32,
    /// Its weapon's auto attack, set at loading from [`CombatRules::weapons`] (through
    /// [`LoadoutData::shot`]); none for a loadout built by hand.
    #[serde(skip)]
    pub auto_attack: Option<SpellData>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags of a spell, each read from data/classes.ron"
)]
pub struct SpellData {
    /// Names it in the fight logs and in the spells the combat screen lists.
    pub name: String,
    /// Melee uses melee attack against melee defense, ranged the ranged ones.
    pub range: Range,
    /// Farthest distance between the two fighters' edges, in meters.
    pub reach: f64,
    /// Damage, as a percentage of the `damage` formula's result.
    pub power: u32,
    /// Ticks before the spell can be cast again (30 ticks per second).
    pub cooldown: u32,
    pub cost: Cost,
    /// What it hits with, which sets how often it stuns.
    pub damage_kind: DamageKind,
    /// Percentage of the hit chance it keeps (`combat::spell_hit_percent`): below 100 for
    /// a clumsy blow; 100 if left out.
    #[serde(default = "full_accuracy")]
    pub accuracy_percent: u32,
    /// Percentage of its damage kind's chance to stun each of its hits has
    /// (`combat::stun_chance`), its mine's blast included: above 100 for a blow meant to
    /// stun, 0 for one that never does; 100 if left out.
    #[serde(default = "full")]
    pub stun_percent: u32,
    /// From its how-manyth hit on the same target a cutting hit of this spell severs the
    /// part it lands on for sure, if it can be (`combat::severs`); never if left out.
    #[serde(default)]
    pub sure_cut_hits: Option<u32>,
    /// Chance, in percent, that a hit of it makes the part it lands on bleed, if that
    /// part does not already (`combat::BleedRules`); never if left out.
    #[serde(default)]
    pub bleed_percent: u32,
    /// The accuracy a hit of it takes off its target for a while, adding up with the
    /// others; none if left out.
    #[serde(default)]
    pub accuracy_drop: Option<AccuracyDrop>,
    /// Elements of the arena's floor it adds to its caster's reserve, up to the class's
    /// `max_elements`: a spell without target nor damage, cast on its caster (`combat`'s
    /// `gather`); 0, a spell like the others, if left out.
    #[serde(default)]
    pub gathers: u32,
    /// Poisons the target it hits (`fighter::Effect::Poisoned`); never if left out.
    #[serde(default)]
    pub poison: Option<PoisonData>,
    /// Holds the target it hits as a trap does (`SpellData::trap`); never if left out.
    #[serde(default)]
    pub hold: Option<TrapData>,
    /// Pulls a target already held (`fighter::Effect::Trapped`, whatever holds it) to
    /// its caster instead of hitting it (`combat::pulled_to`): no hit roll nor damage,
    /// and the target stays held; false if left out.
    #[serde(default)]
    pub pulls: bool,
    /// Carries its caster straight to its target (`combat::rushed_to`), from beyond this
    /// many meters and up to `reach`, before it strikes: only if the caster ends within
    /// this many meters of it. A spell cast in place if left out.
    #[serde(default)]
    pub rushes: Option<f64>,
    /// Percentage of damage it adds on a target already held (`fighter::Effect::Trapped`,
    /// whatever holds it), on top of what holds it; 0 if left out.
    #[serde(default)]
    pub held_damage_percent: u32,
    /// Hits as if its target had no shield (`fighter::Fighter::stats_against`); false if
    /// left out.
    #[serde(default)]
    pub ignores_shield: bool,
    /// What it hits like when it throws each element, in place of its own `power`,
    /// `damage_kind`, `accuracy_drop`, `bleed_percent`, `poison`, `hold` and
    /// `ignores_shield`, set by `Arena::with_layout`; nothing if left out.
    #[serde(default)]
    pub thrown: BTreeMap<Element, Thrown>,
    /// Lays a mine at its target's feet instead of hitting it: the mine blasts with this
    /// spell's power, range and damage kind (`combat::MineRules`); false if left out.
    #[serde(default)]
    pub mine: bool,
    /// Blows of one cast, all landing or none on a single hit roll, each with its own
    /// part, effects and the same damage, until one takes the target out or stuns it; for a mine spell, the mines it lays, set by
    /// its loadout (`LoadoutData::mines_per_cast`). 1 if left out.
    #[serde(default = "one")]
    pub blows: u32,
    /// Never misses, whatever the target's speed or the caster's lost accuracy
    /// (`combat::spell_hit_percent`); false if left out.
    #[serde(default)]
    pub sure_hit: bool,
    /// A ranged spell that falls from above: pillars do not block it
    /// (`combat::shot_blocked`); false if left out.
    #[serde(default)]
    pub over_obstacles: bool,
    /// In meters: it also hits every other fighter standing this close to its target's
    /// center, but its caster and its caster's ally, each on its own hit roll; 0, its
    /// target alone, if left out.
    #[serde(default)]
    pub area: f64,
    /// For a mine spell: its mine is a trap, unseen by the caster's opponents, that
    /// catches the first fighter touching it instead of blasting (`combat::Trap`); none,
    /// a mine that blasts, if left out.
    #[serde(default)]
    pub trap: Option<TrapData>,
}

impl SpellData {
    /// Whether a hit of it may stun, with its own damage kind or a thrown element's.
    #[must_use]
    pub fn may_stun(&self) -> bool {
        let stuns = |kind| matches!(kind, DamageKind::Blunt | DamageKind::Cutting);
        self.power > 0
            && self.trap.is_none()
            && (stuns(self.damage_kind) || self.thrown.values().any(|t| stuns(t.damage_kind)))
    }

    /// How close to its target its caster must be for it to strike, in meters: its reach,
    /// but where it ends for a spell that rushes there.
    #[must_use]
    pub fn strike_reach(&self) -> f64 {
        self.rushes.unwrap_or(self.reach)
    }

    /// Whether it does nothing but hold its target, without hurting it (a net).
    #[must_use]
    pub fn only_holds(&self) -> bool {
        self.hold.is_some() && self.power == 0 && !self.mine
    }

    /// Whether it does no harm by itself, only setting up a blow: it pulls its target,
    /// or only holds it.
    #[must_use]
    pub fn sets_up(&self) -> bool {
        self.pulls || self.only_holds()
    }
}

/// What a trap does to the fighter it catches (`SpellData::trap`): it holds it, neither
/// acting nor moving but still hit, for `ticks`, its hits taking `damage_percent` more;
/// the first hit that takes HP frees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrapData {
    /// 30 per second.
    pub ticks: u32,
    pub damage_percent: u32,
}

/// How a spell hits with an element of the floor (`SpellData::thrown`): as the fields
/// of the same name of `SpellData`, none of its effects if left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thrown {
    pub power: u32,
    pub damage_kind: DamageKind,
    #[serde(default)]
    pub accuracy_drop: Option<AccuracyDrop>,
    #[serde(default)]
    pub bleed_percent: u32,
    #[serde(default)]
    pub poison: Option<PoisonData>,
    #[serde(default)]
    pub hold: Option<TrapData>,
    #[serde(default)]
    pub ignores_shield: bool,
}

/// A poison (`fighter::Effect::Poisoned`): `hp_percent_per_second` of its target's max
/// HP, at least 1, at the end of each of its `seconds`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoisonData {
    pub hp_percent_per_second: u32,
    pub seconds: u32,
}

/// A share of a fighter's accuracy lost for a while (`fighter::Effect::Blinded`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccuracyDrop {
    pub percent: u32,
    /// 30 per second.
    pub ticks: u32,
}

const fn full_accuracy() -> u32 {
    100
}

const fn one() -> u32 {
    1
}

const fn full() -> u32 {
    100
}

/// What casting a spell spends, all of it needed; what is left out costs nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cost {
    pub mana: u32,
    pub endurance: u32,
    /// Elements of the floor, from the caster's reserve (`Fighter::elements`).
    pub elements: u32,
}
