//! Hit, damage, stun, cut and rise chances, sight lines and the way around pillars.

use rand::RngExt;
use serde::Deserialize;

use super::rules::{AccuracyRules, CutRules, DamageKind, Mine, PierceRules, Pillar, StunRules};
use super::spells::distance;
use super::{Arena, RADIUS, Vec2};
use crate::ai::Action;
use crate::design_data::SpellData;
use crate::fighter::injury::{Location, LocationWeights, Side};
use crate::fighter::personality::Personality;
use crate::fighter::{Fighter, Stats, pick};

/// Whether a hit uses melee attack against melee defense (AC against DC)
/// or ranged attack against ranged defense (AL against DL).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Range {
    Melee,
    Ranged,
}

/// Damage of a hit: attack × 100 / (100 + defense), rounded up so that
/// a nonzero attack always deals at least 1, whatever the defense.
#[must_use]
pub fn damage(attacker: &Stats, defender: &Stats, range: Range) -> u32 {
    let (attack, defense) = match range {
        Range::Melee => (attacker.melee_attack, defender.melee_defense),
        Range::Ranged => (attacker.ranged_attack, defender.ranged_defense),
    };
    // u64: attack × 100 overflows u32 above 42 million.
    let damage = (u64::from(attack) * 100).div_ceil(100 + u64::from(defense));
    // Never above the attack, so it fits in a u32.
    u32::try_from(damage).unwrap_or(attack)
}

/// Chance in percent that an attack hits: `even_percent` × 2 × accuracy / (accuracy +
/// target's speed), within `min_percent` and `max_percent`: `even_percent` when the
/// attacker's accuracy equals the target's speed, up to twice that for a far better aim,
/// down to 0 for none.
#[must_use]
pub fn hit_percent(attacker: &Stats, defender: &Stats, rules: &AccuracyRules) -> u32 {
    let accuracy = u64::from(attacker.accuracy);
    let even = u64::from(rules.even_percent);
    let percent = (even * 2 * accuracy)
        .checked_div(accuracy + u64::from(defender.speed))
        .unwrap_or(even);
    // At most twice `even_percent`, so it fits in a u32.
    let percent = u32::try_from(percent).unwrap_or(u32::MAX);
    percent.clamp(rules.min_percent, rules.max_percent.max(rules.min_percent))
}

/// Chance in percent that `spell` hits: `hit_percent` with the accuracy the attacker
/// has for now (`Fighter::accuracy`), times the spell's `accuracy_percent`; 100 for a
/// spell that never misses (`SpellData::sure_hit`).
#[must_use]
pub fn spell_hit_percent(
    attacker: &Fighter,
    defender: &Stats,
    spell: &SpellData,
    rules: &AccuracyRules,
) -> u32 {
    if spell.sure_hit {
        return 100;
    }
    let aim = Stats {
        accuracy: attacker.accuracy(),
        ..attacker.stats
    };
    let percent =
        u64::from(hit_percent(&aim, defender, rules)) * u64::from(spell.accuracy_percent) / 100;
    u32::try_from(percent).unwrap_or(u32::MAX)
}

/// `hundredths` of a percent per tenth of `max_hp` that `damage` takes, in hundredths
/// of a percent, at most 10 000 (sure); 0 for no HP.
fn per_tenth(hundredths: u32, damage: u32, max_hp: u32) -> u64 {
    (u64::from(hundredths) * u64::from(damage) * 10)
        .checked_div(u64::from(max_hp))
        .unwrap_or(0)
        .min(10_000)
}

/// Chance, in hundredths of a percent (10 000 for sure), that a hit taking `damage` HP
/// with a `kind` weapon stuns `target`: the kind's hundredths per tenth of the target's
/// max HP the hit takes, raised by `head_injury_percent` of it per head injury, then
/// `percent` of that (the spell's `SpellData::stun_percent`).
#[must_use]
pub fn stun_chance(
    damage: u32,
    (kind, percent): (DamageKind, u32),
    target: &Fighter,
    rules: &StunRules,
) -> u32 {
    let hundredths = match kind {
        DamageKind::Blunt => rules.blunt_hundredths,
        DamageKind::Cutting => rules.cutting_hundredths,
        DamageKind::Piercing | DamageKind::Neutral => 0,
    };
    let heads = target
        .condition
        .injuries
        .iter()
        .filter(|injury| injury.location == Location::Head)
        .count();
    let heads = u64::try_from(heads).unwrap_or(u64::MAX);
    let raise = heads
        .saturating_mul(u64::from(rules.head_injury_percent))
        .saturating_add(100);
    // hundredths × damage / (max HP / 10) × raise / 100 × percent / 100.
    let chance = (u64::from(hundredths) * u64::from(damage) * 10)
        .saturating_mul(raise)
        .saturating_mul(u64::from(percent))
        .checked_div(u64::from(target.stats.hp).saturating_mul(10_000))
        .unwrap_or(0);
    u32::try_from(chance.min(10_000)).unwrap_or(10_000)
}

/// Chance, in hundredths of a percent (10 000 for sure), that a hit taking `damage` HP
/// with a `kind` weapon paralyses `target`: `paralyse_hundredths` per tenth of its max HP
/// for a piercing one, unless it already is; 0 for any other.
#[must_use]
pub fn paralyse_chance(
    damage: u32,
    kind: DamageKind,
    target: &Fighter,
    rules: &PierceRules,
) -> u32 {
    if kind != DamageKind::Piercing || target.paralysed() {
        return 0;
    }
    let chance = per_tenth(rules.paralyse_hundredths, damage, target.stats.hp);
    u32::try_from(chance).unwrap_or(10_000)
}

/// Whether a cutting hit on `part` taking `damage` HP severs it from `target`, as the
/// hit left it: the head with `fatal_head_percent` if the hit brought it to 0 HP, else
/// with `head_hundredths` per tenth of its max HP the hit takes; a limb, if it still
/// fights, with `limb_hundredths` per tenth, unless it already lost it (a stump); the
/// body never. `sure` severs the head or a limb that can be. Drawn only above 0.
pub fn severs<R: rand::Rng + ?Sized>(
    rng: &mut R,
    (damage, sure): (u32, bool),
    target: &Fighter,
    part: Location,
    rules: &CutRules,
) -> bool {
    let chance = match part {
        Location::Head if sure => 10_000,
        Location::Head if target.is_alive() => {
            per_tenth(rules.head_hundredths, damage, target.stats.hp)
        }
        Location::Head => u64::from(rules.fatal_head_percent.min(100)) * 100,
        Location::Arm(_) | Location::Leg(_) if target.is_fighting() && !target.has_lost(part) => {
            if sure {
                10_000
            } else {
                per_tenth(rules.limb_hundredths, damage, target.stats.hp)
            }
        }
        Location::Arm(_) | Location::Leg(_) | Location::Body => 0,
    };
    chance > 0 && u64::from(rng.random_range(0..10_000_u32)) < chance
}

/// Which limb a fighter loses: an arm or a leg by `weights`, on a side drawn 50/50.
pub fn severed_limb<R: rand::Rng + ?Sized>(rng: &mut R, weights: &LocationWeights) -> Location {
    let side = if rng.random_bool(0.5) {
        Side::Left
    } else {
        Side::Right
    };
    pick(
        rng,
        &[
            (weights.arm, Location::Arm(side)),
            (weights.leg, Location::Leg(side)),
        ],
    )
}

/// Chance, in percent, that `fighter`, down after its latest stun, gets back up: from
/// `rise_percent_most_timid` at boldness 0 to `rise_percent_boldest`
/// at 100, less `rise_percent_lost_per_stun` for each of its stuns after the first.
#[must_use]
pub fn rise_percent(fighter: &Fighter, rules: &StunRules) -> u32 {
    let low = i64::from(rules.rise_percent_most_timid);
    let high = i64::from(rules.rise_percent_boldest);
    let boldness = i64::from(fighter.condition.personality.boldness.value());
    let percent = low + (high - low) * boldness / i64::from(Personality::MAX);
    let lost =
        i64::from(rules.rise_percent_lost_per_stun) * i64::from(fighter.stuns.saturating_sub(1));
    u32::try_from((percent - lost).clamp(0, 100)).unwrap_or(0)
}

/// Damage of a spell: the `damage` formula scaled by its power, in percent, rounded up.
#[must_use]
pub fn spell_damage(attacker: &Stats, defender: &Stats, spell: &SpellData) -> u32 {
    let base = u64::from(damage(attacker, defender, spell.range));
    let scaled = (base * u64::from(spell.power)).div_ceil(100);
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

/// Distance between the edges of two fighters, in meters; 0 when they touch.
#[must_use]
pub fn edge_distance(a: &Fighter, b: &Fighter) -> f64 {
    let offset = Vec2::new(b.position.x - a.position.x, b.position.y - a.position.y);
    (offset.length() - 2.0 * RADIUS).max(0.0)
}

/// Whether a pillar stands across the line from `from` to `to`, blocking a ranged spell.
#[must_use]
pub fn shot_blocked(pillars: &[Pillar], from: Vec2, to: Vec2) -> bool {
    pillars
        .iter()
        .any(|p| segment_distance(Vec2::new(p.x, p.y), from, to) < p.radius)
}

/// Whether a pillar stops `spell` from `caster` to `target`: a ranged spell, unless it
/// flies over them (`SpellData::over_obstacles`), with a pillar across its line.
#[must_use]
pub fn spell_blocked(arena: &Arena, caster: &Fighter, spell: &SpellData, target: &Fighter) -> bool {
    spell.range == Range::Ranged
        && !spell.over_obstacles
        && shot_blocked(&arena.pillars, caster.position, target.position)
}

/// Whether `caster`'s spell `spell` would do anything now against `target`, cooldown
/// and cost aside: a gathering spell on a floor with an element, its reserve not full;
/// one that rushes, on a target too far to strike without it (`SpellData::rushes`);
/// one that pulls, on a target held it can bring
/// closer by [`PULL_MIN`]; one that only holds, on a target nothing holds yet; any other in reach, a ranged one with a clear shot (`spell_blocked`), a mine that
/// blasts with the target out of its own blast.
#[must_use]
pub fn of_use(arena: &Arena, caster: &Fighter, spell: usize, target: &Fighter) -> bool {
    let Some(data) = caster.spells.get(spell) else {
        return false;
    };
    if data.gathers > 0 {
        return arena.element.is_some() && caster.elements.current < caster.elements.max;
    }
    let distance = edge_distance(caster, target);
    distance <= data.reach
        && !spell_blocked(arena, caster, data, target)
        && data.rushes.is_none_or(|stop| distance > stop)
        && (!data.pulls || can_pull(arena, caster, target))
        && !(data.only_holds() && target.trapped().is_some())
        && !(data.mine
            && data.trap.is_none()
            && distance + 2.0 * RADIUS <= arena.mine_rules.blast_radius)
}

/// Least distance a pull must bring its target closer to be of use, in meters.
const PULL_MIN: f64 = RADIUS;

/// Whether `target` is held (`Fighter::trapped`) and pulling it brings it closer to
/// `caster` by at least [`PULL_MIN`].
fn can_pull(arena: &Arena, caster: &Fighter, target: &Fighter) -> bool {
    target.trapped().is_some()
        && distance(target.position, pulled_to(arena, caster, target)) >= PULL_MIN
}

/// Where `target` ends up, pulled by `caster` (`SpellData::pulls`), by `carried_to`.
#[must_use]
pub fn pulled_to(arena: &Arena, caster: &Fighter, target: &Fighter) -> Vec2 {
    carried_to(arena, target, caster, |_| true)
}

/// Where `caster` ends up, rushing at `target` (`SpellData::rushes`), by `carried_to`.
#[must_use]
pub fn rushed_to(arena: &Arena, caster: &Fighter, target: &Fighter) -> Vec2 {
    carried_to(arena, caster, target, |_| true)
}

/// Whether a rush at `target` ends within `stop` meters of it, to strike, and off any
/// mine, as far as `caster` can tell: the traps it does not see (`Arena::sees`) are left
/// out.
pub(crate) fn rush_looks_clear(
    arena: &Arena,
    caster: &Fighter,
    target: &Fighter,
    stop: f64,
) -> bool {
    let seen = |m: &Mine| arena.sees(caster.id, m);
    let to = carried_to(arena, caster, target, seen);
    let mined = arena
        .mines
        .iter()
        .any(|m| seen(m) && distance(m.position, to) < arena.mine_rules.radius + RADIUS);
    !mined && distance(to, target.position) - 2.0 * RADIUS <= stop
}

/// Where `moving` ends up, carried straight to `other` until they touch, stopped before
/// by a pillar or another fighter still in the fight, or on the first armed mine or trap
/// in the way among those that `counts`, which goes off under it on the next tick.
fn carried_to(
    arena: &Arena,
    moving: &Fighter,
    other: &Fighter,
    counts: impl Fn(&Mine) -> bool,
) -> Vec2 {
    let from = moving.position;
    let line = Vec2::new(other.position.x - from.x, other.position.y - from.y);
    let length = line.length();
    let room = length - 2.0 * RADIUS;
    if room <= 0.0 {
        return from;
    }
    let along = Vec2::new(line.x / length, line.y / length);
    // How far ahead on the way the point nearest to (x, y) is, if the way passes
    // within `clearance` of it, and how far aside.
    let crossed = |x: f64, y: f64, clearance: f64| {
        let offset = Vec2::new(x - from.x, y - from.y);
        let ahead = offset.x * along.x + offset.y * along.y;
        let aside = (offset.x * along.y - offset.y * along.x).abs();
        (ahead > 0.0 && aside < clearance).then_some((ahead, aside))
    };
    let others = arena
        .fighters
        .iter()
        .filter(|f| f.is_fighting() && f.id != moving.id && f.id != other.id)
        .map(|f| Pillar {
            x: f.position.x,
            y: f.position.y,
            radius: RADIUS,
        });
    let edges = arena.pillars.iter().copied().chain(others).filter_map(|p| {
        let clearance = p.radius + RADIUS;
        crossed(p.x, p.y, clearance)
            .map(|(ahead, aside)| ahead - libm::sqrt(clearance * clearance - aside * aside))
    });
    let mines = arena
        .mines
        .iter()
        .filter(|m| m.armed_at <= arena.tick && counts(m))
        .filter_map(|m| {
            let reach = arena.mine_rules.radius + RADIUS;
            crossed(m.position.x, m.position.y, reach).map(|(ahead, _)| ahead)
        });
    let travel = edges.chain(mines).fold(room, f64::min).max(0.0);
    Vec2::new(from.x + along.x * travel, from.y + along.y * travel)
}

/// `Fighter::can_cast` against `target`: the auto attack as soon as none of the other
/// spells is both affordable and of use (`of_use`), so that a fighter with only a mine
/// too close to lay or nothing to gather still strikes with its weapon; and, for a
/// shooter `caught` by the target, as soon as none of them is ready (cooldown included),
/// so that it fights between its spells instead of waiting to be hit.
#[must_use]
pub fn can_cast_on(arena: &Arena, caster: &Fighter, spell: usize, target: &Fighter) -> bool {
    let useful = |s| of_use(arena, caster, s, target);
    if Some(spell) == caster.auto_attack && caught(caster, target) {
        let other_ready = (0..caster.spells.len())
            .filter(|&s| Some(s) != caster.auto_attack)
            .any(|s| caster.can_cast_when(s, useful) && useful(s));
        // Every other spell counted as of no use: only cooldown and cost are left.
        return !other_ready && caster.can_cast_when(spell, |_| false) && useful(spell);
    }
    caster.can_cast_when(spell, useful)
}

/// An enemy threatens a fighter within its longest reach plus this margin, in meters.
pub const THREAT_MARGIN: f64 = 1.0;

/// The longest reach `f` strikes at (`SpellData::strike_reach`: a rush first closes in,
/// it does not strike from afar), among its spells but those that only set up a blow
/// (`SpellData::sets_up`), harmless by themselves, in meters.
#[must_use]
pub fn longest_reach(f: &Fighter) -> f64 {
    f.spells
        .iter()
        .filter(|s| !s.sets_up())
        .map(SpellData::strike_reach)
        .fold(0.0, f64::max)
}

/// Whether `caster` outranges `target` (its longest reach beyond `target`'s threat) but
/// stands within that threat: a shooter the enemy has closed in on.
fn caught(caster: &Fighter, target: &Fighter) -> bool {
    let threat = longest_reach(target) + THREAT_MARGIN;
    longest_reach(caster) > threat && edge_distance(caster, target) <= threat
}

/// Whether `f` chose a cast it can make on its chosen target (`can_cast_on`).
pub(super) fn chose_castable(arena: &Arena, f: &Fighter) -> bool {
    let Action::Cast { spell, target } = f.action else {
        return false;
    };
    arena
        .fighter(target)
        .map_or_else(|| f.can_cast(spell), |t| can_cast_on(arena, f, spell, t))
}

/// Distance from `point` to the segment from `a` to `b`.
pub(super) fn segment_distance(point: Vec2, a: Vec2, b: Vec2) -> f64 {
    let along = Vec2::new(b.x - a.x, b.y - a.y);
    let squared = along.x * along.x + along.y * along.y;
    let t = if squared > 0.0 {
        (((point.x - a.x) * along.x + (point.y - a.y) * along.y) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Vec2::new(a.x + t * along.x - point.x, a.y + t * along.y - point.y).length()
}

/// Extra turn, in radians, past the edge of a pillar in the way: enough to clear it.
const AROUND_PILLAR: f64 = 0.1;

/// Which way a fighter at `from` walks to reach `to`: straight there, or, when a pillar
/// it cannot walk through stands ahead in the way, past the edge of the nearest such
/// pillar, on the side of `to`.
#[must_use]
pub fn path_direction(pillars: &[Pillar], from: Vec2, to: Vec2) -> Vec2 {
    let straight = Vec2::new(to.x - from.x, to.y - from.y);
    let length = straight.length();
    if length <= 0.0 {
        return straight;
    }
    // The pillar's center seen from `from`, how close one may walk by, how far ahead.
    let mut nearest: Option<(Vec2, f64, f64)> = None;
    for p in pillars {
        let clearance = p.radius + RADIUS;
        let center = Vec2::new(p.x - from.x, p.y - from.y);
        let ahead = (center.x * straight.x + center.y * straight.y) / length;
        let in_way = segment_distance(Vec2::new(p.x, p.y), from, to) < clearance;
        if ahead > 0.0 && in_way && nearest.is_none_or(|(_, _, a)| ahead < a) {
            nearest = Some((center, clearance, ahead));
        }
    }
    let Some((center, clearance, _)) = nearest else {
        return straight;
    };
    let distance = center.length();
    let edge = if distance > clearance {
        libm::asin(clearance / distance)
    } else {
        std::f64::consts::FRAC_PI_2
    };
    let turned = |side: f64| {
        let angle = side * (edge + AROUND_PILLAR);
        let (sin, cos) = (libm::sin(angle), libm::cos(angle));
        Vec2::new(
            center.x * cos - center.y * sin,
            center.x * sin + center.y * cos,
        )
    };
    // Turn towards the side of the line to the pillar where `to` lies. Right behind
    // it, towards higher y, or higher x for a pillar straight up or down: of two
    // fighters facing each other across a pillar, both go the same way round and
    // meet, instead of chasing each other around it.
    let cross = center.x * straight.y - center.y * straight.x;
    if cross.abs() >= 1e-9 * length * length {
        return turned(if cross > 0.0 { 1.0 } else { -1.0 });
    }
    let (left, right) = (turned(1.0), turned(-1.0));
    if (left.y, left.x) >= (right.y, right.x) {
        left
    } else {
        right
    }
}
