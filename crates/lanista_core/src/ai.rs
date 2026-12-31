use crate::combat::{
    Arena, METERS_PER_SPEED, Mine, Pillar, RADIUS, Range, THREAT_MARGIN, TICKS_PER_SECOND, Vec2,
    can_cast_on, edge_distance, longest_reach, of_use, path_direction, pulled_to, rush_looks_clear,
    shot_blocked, spell_damage, spell_hit_percent,
};
use crate::design_data::SpellData;
use crate::fighter::form::Form;
use crate::fighter::illness::IllnessLevel;
use crate::fighter::morale::Morale;
use crate::fighter::personality::{Personality, Temperament};
use crate::fighter::{Condition, Effect, Fighter, FighterId};
use crate::melee::{in_danger, in_final};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Action {
    #[default]
    Wait,
    /// Move at full speed in this direction; its length is ignored.
    Move(Vec2),
    /// Cast spell `spell` (index in the fighter's `spells`) on `target`, as soon as possible
    /// until the next decision.
    Cast { spell: usize, target: FighterId },
}

/// Decides for one fighter; called every `TICKS_PER_DECISION` ticks.
pub trait CombatAi {
    fn decide(&mut self, arena: &Arena, me: FighterId) -> Action;
}

/// Score of closing in on an enemy no spell can reach. Any positive value works:
/// moving is only offered when no cast is possible.
const MOVE_SCORE: f64 = 1.0;
// ponytail: AI weights in code like `MOVE_SCORE`; move them to `data/` once balancing needs it.
/// Retreat score of a fighter with fear 1 at 0 HP; casts score the share of the
/// target's HP they take, so 1 is a killing blow.
const RETREAT_WEIGHT: f64 = 2.0;
/// Ticks without a blow taking HP (`Arena::last_blow`) after which the crowd's patience
/// runs out: fear no longer makes anyone back away, so that two fearful fighters of the
/// same reach, each keeping out of the other's, do not wait out the time limit.
pub const STANDOFF_TICKS: u32 = 150;
/// Below this retreat score a fighter still closes in and fights normally.
const RETREAT_MIN: f64 = 0.1;
/// Score of stepping in on an enemy in reach while no spell is ready, at boldness 100.
const PRESS_SCORE: f64 = 0.05;
/// Closer than this, in meters, there is nothing left to press.
const PRESS_MIN_DISTANCE: f64 = 0.1;
/// Score of a shooter stepping back from an enemy it outranges while no spell is ready:
/// above a showman's wait would be a choice, any positive value works otherwise.
const KITE_SCORE: f64 = 0.05;
/// Score of a shooter stepping aside from the pillar that blocks a shot in reach while
/// no spell is ready: any positive value works.
const CLEAR_SHOT_SCORE: f64 = 0.05;
/// Ticks a showman at ego 100 waits for its strongest spell instead of a weaker hit.
const SHOW_WAIT_TICKS: f64 = 60.0;
/// Share of the strongest spell's value a showman gives to waiting for it.
const SHOW_WAIT_VALUE: f64 = 0.9;
/// Share of its best throw's value a fighter gives to gathering elements for it: below
/// the throw, so it throws whenever it can pay for it.
const GATHER_VALUE: f64 = 0.9;
/// Share of its best following blow's value a fighter gives to pulling a held target
/// within reach of it: below the blow, so it strikes whenever it already reaches.
const PULL_VALUE: f64 = 0.9;
/// Share of its best following blow's value a fighter gives to holding its target for it
/// without hurting it: below the blow, so it strikes whenever it already reaches.
const HOLD_VALUE: f64 = 0.9;
/// Ticks of walk a rush must save on a target that does not outrange the fighter: closer
/// than that, it walks and keeps the rush for when it is needed.
const RUSH_WALK_TICKS: f64 = 15.0;

/// Utility AI: gives every possible action a score and plays the best one.
/// Its condition (personality, morale, form, injuries, illness) changes the scores,
/// so an injured or fearful fighter fights differently; a neutral one ignores it.
// ponytail: aims at the nearest enemy only; a shooter backs straight away, not along a wall.
#[derive(Debug, Default)]
pub struct UtilityAi;

impl CombatAi for UtilityAi {
    fn decide(&mut self, arena: &Arena, me: FighterId) -> Action {
        best(&score_actions(arena, me))
    }
}

/// How far a trait or gauge is above its neutral value, from -1 to 1.
fn offset(value: u32, neutral: u32) -> f64 {
    (f64::from(value) - f64::from(neutral)) / f64::from(neutral)
}

/// How much a fighter wants out of the fight once hurt, from 0 (neutral or bolder) to 1.
/// Up with timidity, injuries, illness, low form and low morale; down with boldness.
/// Always 0 for a berserker.
#[must_use]
pub fn fear(condition: &Condition) -> f64 {
    let p = &condition.personality;
    if p.temperament == Temperament::Berserker {
        return 0.0;
    }
    let illness = condition.illness.map_or(0.0, |ill| match ill.level {
        IllnessLevel::Mild => 0.1,
        IllnessLevel::Moderate => 0.2,
        IllnessLevel::Severe => 0.3,
    });
    let injuries = u32::try_from(condition.injuries.len()).unwrap_or(u32::MAX);
    let fear = -0.75 * offset(p.boldness.value(), Personality::NEUTRAL)
        - 0.2 * offset(condition.morale.value(), Morale::NEUTRAL)
        + 0.2 * (1.0 - f64::from(condition.form.value()) / f64::from(Form::MAX))
        + 0.15 * f64::from(injuries)
        + illness;
    fear.clamp(0.0, 1.0)
}

/// Every action worth considering for `me`, with its score; higher is better.
/// A cast scores the share of the target's HP it is expected to take, given its chance
/// to hit; waiting scores 0, or the
/// value a showman sees in its strongest spell about to be ready; closing in scores
/// `MOVE_SCORE`; rushing scores as its blow, if needed and possible (`rush_value`);
/// gathering elements scores `GATHER_VALUE` of the best spell they pay for,
/// while the reserve is not full; pulling a held target scores `PULL_VALUE` of the best
/// spell that only then reaches it, and holding it without hurting it `HOLD_VALUE` of the
/// best blow ready before it gets free; a fearful, hurt fighter scores backing away from a
/// threatening enemy while it has room to get out of its reach (`can_back_off`), and
/// otherwise fights as if unafraid.
/// A pillar between the two makes ranged spells useless: the fighter walks around it,
/// as it closes in around any pillar or mine in its way (`Arena::obstacles`); in reach
/// of such a shot, with no spell ready, it steps aside to clear it
/// (`clear_shot_direction`). After `STANDOFF_TICKS` without a blow, fear no longer
/// makes it back away. A mine
/// not yet armed whose blast would reach it scores stepping away (`escape_mine`); a mine
/// spell is not cast on a target within its own blast. In a melee, a fighter the next check
/// would put out (`in_danger`), or in the final (`in_final`), neither backs away nor
/// waits: it goes for a hit.
#[must_use]
pub fn score_actions(arena: &Arena, me: FighterId) -> Vec<(Action, f64)> {
    let mut scored = vec![(Action::Wait, 0.0)];
    let Some(me) = arena.fighter(me) else {
        return scored;
    };
    let Some(target) = nearest_enemy(arena, me) else {
        return scored;
    };
    let distance = edge_distance(me, target);
    let blocked = shot_blocked(&arena.pillars, me.position, target.position);
    let usable =
        |data: &SpellData| !(blocked && data.range == Range::Ranged && !data.over_obstacles);
    // How far a pull, a net or a rush worth casting now reaches: no need to close in on its target.
    let mut setup_reach: f64 = 0.0;
    for (spell, data) in me.spells.iter().enumerate() {
        if !(can_cast_on(arena, me, spell, target) && of_use(arena, me, spell, target)) {
            continue;
        }
        let on = if data.gathers > 0 { me.id } else { target.id };
        let value = spell_value(me, target, data, arena);
        if data.sets_up() || data.rushes.is_some() {
            // No blow to follow, or no need or way to rush.
            if value <= 0.0 {
                continue;
            }
            setup_reach = setup_reach.max(data.reach);
        }
        scored.push((Action::Cast { spell, target: on }, value));
    }
    let can_cast = scored.len() > 1;
    // A shot in reach that a pillar stops: stepping aside clears the line.
    let shot_hidden = blocked
        && me
            .spells
            .iter()
            .any(|s| !usable(s) && !s.mine && !s.sets_up() && distance <= s.reach);
    let endangered = in_danger(arena, me) || in_final(arena);
    if !endangered {
        scored[0].1 = show_wait_value(me, target, distance, arena);
    }

    let standoff = arena.tick.saturating_sub(arena.last_blow) >= STANDOFF_TICKS;
    let retreat = if endangered || standoff {
        0.0
    } else {
        fear(&me.condition) * (1.0 - share(me.hp, me.stats.hp)) * RETREAT_WEIGHT
    };
    let toward = path_direction(&arena.obstacles(me.id), me.position, target.position);
    let usable_reach = me
        .spells
        .iter()
        .filter(|s| usable(s) && !s.sets_up())
        .map(SpellData::strike_reach)
        .fold(setup_reach, f64::max);
    let away = Vec2::new(
        me.position.x - target.position.x,
        me.position.y - target.position.y,
    );
    // Out of the target's reach once backed away by this much, in meters; 0 or less
    // when not threatened.
    let escape = longest_reach(target) + THREAT_MARGIN - distance;
    // A shooter outranging the target in its reach keeps away while its spells cool down.
    let kite = (!can_cast
        && distance <= usable_reach
        && usable_reach > longest_reach(target) + THREAT_MARGIN)
        .then(|| kite_direction(arena, me, away))
        .flatten();
    if retreat > RETREAT_MIN && escape >= 0.0 && can_back_off(arena, me, away, escape) {
        scored.push((Action::Move(away), retreat));
    } else if let Some(direction) = kite {
        scored.push((Action::Move(direction), KITE_SCORE));
    } else if distance > usable_reach {
        scored.push((Action::Move(toward), MOVE_SCORE));
    } else if !can_cast && shot_hidden {
        let aside = clear_shot_direction(arena, me, target).unwrap_or(toward);
        scored.push((Action::Move(aside), CLEAR_SHOT_SCORE));
    } else if !can_cast && distance > PRESS_MIN_DISTANCE {
        let press = if endangered {
            1.0
        } else {
            let personality = &me.condition.personality;
            // A berserker presses harder the more it is hurt.
            let rage = if personality.temperament == Temperament::Berserker {
                1.0 - share(me.hp, me.stats.hp)
            } else {
                0.0
            };
            offset(personality.boldness.value(), Personality::NEUTRAL).max(rage)
        };
        if press > 0.0 {
            scored.push((Action::Move(toward), press * PRESS_SCORE));
        }
    }
    scored.extend(escape_mine(arena, me, target));
    scored
}

/// Stepping away from the mine not yet armed, among those `me` sees (`Arena::sees`),
/// whose blast would hurt it most, or a trap of its own that would catch it, worth the
/// share of its HP that blast or bite would take; straight away from `target` when the
/// mine lies right under it. Nothing without such a mine.
fn escape_mine(arena: &Arena, me: &Fighter, target: &Fighter) -> Option<(Action, f64)> {
    let gap = |from: Vec2| Vec2::new(me.position.x - from.x, me.position.y - from.y);
    let reach = |m: &Mine| {
        if arena.trap_of(m).is_some() {
            RADIUS + arena.mine_rules.radius
        } else {
            arena.mine_rules.blast_radius
        }
    };
    arena
        .mines
        .iter()
        .filter(|m| {
            arena.sees(me.id, m) && m.armed_at > arena.tick && gap(m.position).length() <= reach(m)
        })
        .filter_map(|m| {
            let owner = arena.fighter(m.owner)?;
            let spell = owner.spells.get(m.spell)?;
            let value = share(spell_damage(&owner.stats, &me.stats, spell), me.hp);
            let away = gap(m.position);
            let away = if away.length() > 0.0 {
                away
            } else {
                gap(target.position)
            };
            Some((Action::Move(away), value))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// `part` / `whole`, 0 when `whole` is 0.
fn share(part: u32, whole: u32) -> f64 {
    if whole == 0 {
        0.0
    } else {
        f64::from(part) / f64::from(whole)
    }
}

/// What casting `spell` now on `target`, or on itself to gather, is worth to `me`.
fn spell_value(me: &Fighter, target: &Fighter, spell: &SpellData, arena: &Arena) -> f64 {
    if spell.gathers > 0 {
        gather_value(me, target, arena)
    } else if spell.pulls {
        pull_value(me, target, arena)
    } else if spell.only_holds() {
        hold_value(me, target, spell, arena)
    } else if let Some(stop) = spell.rushes {
        rush_value(me, target, (spell, stop), arena)
    } else {
        cast_value(me, target, spell, arena)
    }
}

/// Share of the target's current HP a spell is expected to take: what it takes on a hit,
/// above 1 for overkill, more on a target already held for a blow that is stronger then
/// (`SpellData::held_damage_percent`), times the chance to hit.
fn cast_value(me: &Fighter, target: &Fighter, spell: &SpellData, arena: &Arena) -> f64 {
    let hit = f64::from(spell_hit_percent(me, &target.stats, spell, &arena.accuracy)) / 100.0;
    let blows = if spell.mine { 1 } else { spell.blows };
    let held = target
        .trapped()
        .map_or(1.0, |_| 1.0 + f64::from(spell.held_damage_percent) / 100.0);
    held * share(
        spell_damage(
            &me.stats,
            &target.stats_against(spell, &arena.pierce),
            spell,
        ) * blows,
        target.hp,
    ) * hit
}

/// What gathering elements is worth: `GATHER_VALUE` of the best spell that spends some,
/// on the target, whatever its reach or cooldown.
fn gather_value(me: &Fighter, target: &Fighter, arena: &Arena) -> f64 {
    me.spells
        .iter()
        .filter(|data| data.cost.elements > 0)
        .map(|data| cast_value(me, target, data, arena))
        .fold(0.0, f64::max)
        * GATHER_VALUE
}

/// What pulling `target`, held, is worth: `PULL_VALUE` of the best spell that hits it
/// from where it ends up (`pulled_to`) but not from here, affordable and ready before
/// it gets free; 0 without one. A blow outranging the target's own is worth no pull if
/// walking gets it in reach before then (`walk_ticks`): pulled in, the target could
/// strike back.
fn pull_value(me: &Fighter, target: &Fighter, arena: &Arena) -> f64 {
    let held = target
        .effects
        .iter()
        .find(|l| matches!(l.effect, Effect::Trapped { .. }))
        .map_or(0, |l| l.ticks_left);
    let pulled = pulled_to(arena, me, target);
    let gap = Vec2::new(pulled.x - me.position.x, pulled.y - me.position.y).length();
    let (now, then) = (edge_distance(me, target), gap - 2.0 * RADIUS);
    me.spells
        .iter()
        .enumerate()
        .filter(|&(s, data)| {
            data.reach < now
                && data.reach >= then
                && (data.reach <= longest_reach(target)
                    || walk_ticks(me, now - data.reach, arena) >= f64::from(held))
                && !(data.mine || data.sets_up() || data.gathers > 0 || data.rushes.is_some())
                && me.cooldowns[s] < held
                && me.can_afford(s)
        })
        .map(|(_, data)| cast_value(me, target, data, arena))
        .fold(0.0, f64::max)
        * PULL_VALUE
}

/// What rushing at `target` is worth: its blow's `cast_value`, or 0 if `me` foresees that
/// it would be stopped too far to strike or on a mine (`rush_looks_clear`), or if walking
/// within `stop` meters takes under `RUSH_WALK_TICKS`, unless the target outranges it: a
/// shooter would back away.
fn rush_value(
    me: &Fighter,
    target: &Fighter,
    (rush, stop): (&SpellData, f64),
    arena: &Arena,
) -> f64 {
    let near = walk_ticks(me, edge_distance(me, target) - stop, arena) < RUSH_WALK_TICKS;
    let outranged = longest_reach(target) > longest_reach(me);
    if near && !outranged || !rush_looks_clear(arena, me, target, stop) {
        return 0.0;
    }
    cast_value(me, target, rush, arena)
}

/// Ticks `me` takes to walk `meters` on the arena's floor.
fn walk_ticks(me: &Fighter, meters: f64, arena: &Arena) -> f64 {
    let step = f64::from(me.stats.speed) * METERS_PER_SPEED * f64::from(arena.speed_percent)
        / 100.0
        / f64::from(TICKS_PER_SECOND);
    meters / step
}

/// What holding `target` with `net`, which does not hurt it (`SpellData::only_holds`), is
/// worth: `HOLD_VALUE` of the best blow affordable and ready before it gets free, whatever
/// its reach, times the net's chance to hit; 0 without one.
fn hold_value(me: &Fighter, target: &Fighter, net: &SpellData, arena: &Arena) -> f64 {
    let held = net.hold.map_or(0, |h| h.ticks);
    let hit = f64::from(spell_hit_percent(me, &target.stats, net, &arena.accuracy)) / 100.0;
    me.spells
        .iter()
        .enumerate()
        .filter(|&(s, data)| {
            !(data.mine || data.sets_up() || data.gathers > 0)
                && me.cooldowns[s] < held
                && me.can_afford(s)
        })
        .map(|(_, data)| cast_value(me, target, data, arena))
        .fold(0.0, f64::max)
        * hit
        * HOLD_VALUE
}

/// What waiting is worth to a showman: a share of its strongest spell's value when
/// that spell reaches the target, is affordable and will be ready soon; 0 otherwise.
fn show_wait_value(me: &Fighter, target: &Fighter, distance: f64, arena: &Arena) -> f64 {
    let flair = offset(me.condition.personality.ego.value(), Personality::NEUTRAL);
    if flair <= 0.0 {
        return 0.0;
    }
    let Some((spell, data)) = me
        .spells
        .iter()
        .enumerate()
        .filter(|(_, data)| distance <= data.strike_reach())
        .max_by_key(|(_, data)| spell_damage(&me.stats, &target.stats, data))
    else {
        return 0.0;
    };
    let cooldown = f64::from(me.cooldowns[spell]);
    if cooldown > 0.0 && cooldown <= flair * SHOW_WAIT_TICKS && me.can_afford(spell) {
        cast_value(me, target, data, arena) * SHOW_WAIT_VALUE
    } else {
        0.0
    }
}

/// Whether `me` has room to back away along `direction` far enough to get `escape`
/// meters away, and at least half a meter, before a wall: a fighter that cannot get out
/// of reach fights instead, rather than wait against a wall to be hit.
fn can_back_off(arena: &Arena, me: &Fighter, direction: Vec2, escape: f64) -> bool {
    room(arena, me, direction) >= escape.max(0.5)
}

/// Meters `me` can walk along `direction` before a wall; 0 for no direction.
fn room(arena: &Arena, me: &Fighter, direction: Vec2) -> f64 {
    let length = direction.length();
    if length <= 0.0 {
        return 0.0;
    }
    let (low, high) = arena.reachable();
    let room = |position: f64, step: f64, low: f64, high: f64| {
        if step > 0.0 {
            (high - position) / step
        } else if step < 0.0 {
            (low - position) / step
        } else {
            f64::INFINITY
        }
    };
    let (dx, dy) = (direction.x / length, direction.y / length);
    room(me.position.x, dx, low.x, high.x).min(room(me.position.y, dy, low.y, high.y))
}

/// Cosine and sine of the turns a shooter tries, in order, to back away from its
/// target: straight, then 30, 60 and 90 degrees to either side.
const KITE_TURNS: [(f64, f64); 7] = [
    (1.0, 0.0),
    (0.866_025_403_784_438_6, 0.5),
    (0.866_025_403_784_438_6, -0.5),
    (0.5, 0.866_025_403_784_438_6),
    (0.5, -0.866_025_403_784_438_6),
    (0.0, 1.0),
    (0.0, -1.0),
];
/// Room, in meters, a shooter wants ahead to back away that way.
const KITE_ROOM: f64 = 2.0;

/// Which way a shooter steps to clear its shot at `target` of the nearest pillar across
/// it: square to the line between them, on the side away from the pillar's center (the
/// other side without `KITE_ROOM` before a wall), so it keeps its distance instead of
/// walking into the target's reach; none without a pillar across or room on either side.
fn clear_shot_direction(arena: &Arena, me: &Fighter, target: &Fighter) -> Option<Vec2> {
    let (from, to) = (me.position, target.position);
    let pillar = arena
        .pillars
        .iter()
        .filter(|p| shot_blocked(std::slice::from_ref(p), from, to))
        .min_by(|a, b| {
            let gap = |p: &&Pillar| Vec2::new(p.x - from.x, p.y - from.y).length();
            gap(a).total_cmp(&gap(b))
        })?;
    let square = Vec2::new(from.y - to.y, to.x - from.x);
    let side = (pillar.x - from.x) * square.x + (pillar.y - from.y) * square.y;
    let away = if side > 0.0 {
        Vec2::new(-square.x, -square.y)
    } else {
        square
    };
    [away, Vec2::new(-away.x, -away.y)]
        .into_iter()
        .find(|&direction| room(arena, me, direction) >= KITE_ROOM)
}

/// Which way a shooter backs away from its target, `away` from it: the first of
/// `KITE_TURNS` with `KITE_ROOM` ahead before a wall, so that it slides along the walls
/// instead of pinning itself against one; none without such room.
fn kite_direction(arena: &Arena, me: &Fighter, away: Vec2) -> Option<Vec2> {
    KITE_TURNS
        .iter()
        .map(|&(cos, sin)| Vec2::new(away.x * cos - away.y * sin, away.x * sin + away.y * cos))
        .find(|&direction| room(arena, me, direction) >= KITE_ROOM)
}

/// The highest-scored action; on a tie, the first one.
fn best(scored: &[(Action, f64)]) -> Action {
    let mut best = (Action::Wait, f64::NEG_INFINITY);
    for &(action, score) in scored {
        if score > best.1 {
            best = (action, score);
        }
    }
    best.0
}

/// The closest other fighter standing and not an ally, so a fighter down is left alone,
/// among its prey first (`Arena::hunts`); on a tie, the lowest ID.
// ponytail: a prey is chased across the arena past any closer enemy; weigh it by
// distance if hunters fare too badly.
fn nearest_enemy<'a>(arena: &'a Arena, me: &Fighter) -> Option<&'a Fighter> {
    let mut nearest: Option<(&Fighter, bool, f64)> = None;
    for f in arena
        .fighters
        .iter()
        .filter(|f| f.is_standing() && f.id != me.id && !arena.allied(me.id, f.id))
    {
        let prey = arena.hunts.contains(&(me.id, f.id));
        let distance = edge_distance(me, f);
        if nearest.is_none_or(|(_, p, d)| (prey, -distance) > (p, -d)) {
            nearest = Some((f, prey, distance));
        }
    }
    nearest.map(|(f, _, _)| f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{RADIUS, tick};
    use crate::design_data::DesignData;
    use crate::duel::STATS;
    use crate::fighter::personality::TraitValue;
    use crate::fighter::{ClassId, Lasting, test_fighter};

    #[test]
    fn waits_when_alone() {
        let arena = Arena::new(20.0, 20.0, vec![test_fighter(0, 5.0, 5.0)], 0);
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
    }

    #[test]
    fn moves_toward_an_enemy_out_of_reach() {
        let fighters = vec![test_fighter(0, 5.0, 5.0), test_fighter(1, 10.0, 5.0)];
        let arena = Arena::new(20.0, 20.0, fighters, 0);
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(5.0, 0.0))
        );
    }

    #[test]
    fn casts_on_an_enemy_in_reach() {
        let fighters = vec![test_fighter(0, 5.0, 5.0), test_fighter(1, 6.5, 5.0)];
        let arena = Arena::new(20.0, 20.0, fighters, 0);
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Cast {
                spell: 0,
                target: FighterId(1)
            }
        );
    }

    #[test]
    fn goes_for_its_prey_first() {
        let fighters = vec![
            test_fighter(0, 5.0, 5.0),
            test_fighter(1, 6.5, 5.0),
            test_fighter(2, 15.0, 5.0),
        ];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        arena.hunts.push((FighterId(0), FighterId(2)));
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(10.0, 0.0))
        );
        arena.fighters[2].stunned_ticks = 10;
        assert!(matches!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Cast {
                target: FighterId(1),
                ..
            }
        ));
    }

    #[test]
    fn leaves_a_fighter_down_alone() {
        let fighters = vec![test_fighter(0, 5.0, 5.0), test_fighter(1, 6.5, 5.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        arena.fighters[1].stunned_ticks = 10;
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
    }

    #[test]
    fn waits_in_reach_while_on_cooldown() {
        let fighters = vec![test_fighter(0, 5.0, 5.0), test_fighter(1, 6.5, 5.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        arena.fighters[0].cooldowns[0] = 10;
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
    }

    #[test]
    fn steps_off_a_mine_before_it_is_armed_and_lays_none_on_a_target_too_close() {
        use crate::combat::{Mine, MineRules};
        let fighters = vec![test_fighter(0, 5.0, 5.0), test_fighter(1, 6.5, 5.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        arena.mine_rules = MineRules {
            arm_ticks: 30,
            life_ticks: 900,
            radius: 0.3,
            blast_radius: 1.5,
            max_per_fighter: 3,
        };
        arena.fighters[1].spells[0].power = 300;
        arena.mines.push(Mine {
            position: Vec2::new(5.0, 5.0),
            owner: FighterId(1),
            spell: 0,
            armed_at: 30,
            gone_at: 900,
        });
        // Right under it: away from the enemy, rather than a weaker hit.
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(-1.5, 0.0))
        );
        arena.mines.clear();
        let spell = &mut arena.fighters[0].spells[0];
        (spell.mine, spell.reach) = (true, 8.0);
        // 1.5 m between centers: its own mine would blast it too, so it backs away to
        // lay it, out of the reach of the enemy's blow.
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(-1.5, 0.0))
        );
        arena.fighters[1].position = Vec2::new(10.0, 5.0);
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Cast {
                spell: 0,
                target: FighterId(1)
            }
        );
    }

    #[test]
    fn a_shooter_keeps_away_from_a_melee_fighter_while_its_spells_cool_down() {
        let shooter = |x| {
            let mut f = test_fighter(0, x, 10.0);
            (f.spells[0].range, f.spells[0].reach) = (Range::Ranged, 8.0);
            f
        };
        let fighters = vec![shooter(10.0), test_fighter(1, 13.0, 10.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), hit());
        arena.fighters[0].cooldowns[0] = 10;
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(-3.0, 0.0))
        );
        // Against a wall, it slides along it rather than pin itself there.
        arena.fighters[0].position = Vec2::new(1.0, 10.0);
        arena.fighters[1].position = Vec2::new(4.0, 10.0);
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(0.0, -3.0))
        );
        // A shooter that does not outrange its target waits for its spell.
        arena.fighters[1].spells[0].reach = 8.0;
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
    }

    #[test]
    fn gathers_while_it_cannot_pay_for_a_throw_then_throws() {
        use crate::combat::{ArenaLayout, Element};
        use crate::fighter::test_thrower;

        let fighters = vec![test_thrower(0, 5.0, 5.0), test_fighter(1, 10.0, 5.0)];
        let floor = ArenaLayout {
            width: 20.0,
            height: 20.0,
            speed_percent: 100,
            pillars: Vec::new(),
            door: crate::combat::Vec2::new(10.0, 0.0),
        };
        let mut arena =
            Arena::new(20.0, 20.0, fighters.clone(), 0).with_layout(&floor, Element::Stone);
        let gather = Action::Cast {
            spell: 1,
            target: FighterId(0),
        };
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), gather);
        arena.fighters[0].elements.current = 2;
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Cast {
                spell: 2,
                target: FighterId(1)
            }
        );
        // A full reserve, the throw cooling down: nothing more to gather.
        arena.fighters[0].elements.current = 4;
        arena.fighters[0].cooldowns[2] = 10;
        assert_ne!(UtilityAi.decide(&arena, FighterId(0)), gather);
        // Nothing to gather on a floor without an element.
        let arena = Arena::new(20.0, 20.0, fighters, 0);
        assert_ne!(UtilityAi.decide(&arena, FighterId(0)), gather);
    }

    #[test]
    fn rushes_only_at_a_target_worth_it_that_it_foresees_reaching() {
        use crate::combat::{Mine, MineRules};
        use crate::design_data::TrapData;

        let mut me = test_fighter(0, 5.0, 5.0);
        let mut rush = me.spells[0].clone();
        (rush.rushes, rush.reach) = (Some(1.0), 5.0);
        me.spells.push(rush);
        me.cooldowns.push(0);
        let fighters = vec![me, test_fighter(1, 10.0, 5.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        arena.mine_rules = MineRules {
            arm_ticks: 30,
            life_ticks: 900,
            radius: 0.3,
            blast_radius: 1.5,
            max_per_fighter: 3,
        };
        let decide = |arena: &Arena| UtilityAi.decide(arena, FighterId(0));
        let rushes = Action::Cast {
            spell: 1,
            target: FighterId(1),
        };
        assert_eq!(decide(&arena), rushes);
        // Cooling down, or out of its reach: it walks up to its other blow.
        arena.fighters[0].cooldowns[1] = 10;
        assert_eq!(decide(&arena), Action::Move(Vec2::new(5.0, 0.0)));
        arena.fighters[0].cooldowns[1] = 0;
        arena.fighters[1].position.x = 12.0;
        assert_eq!(decide(&arena), Action::Move(Vec2::new(7.0, 0.0)));
        // Under half a second away at 3 m/s: it walks, unless a shooter would back away.
        arena.fighters[1].position.x = 8.4;
        assert!(matches!(decide(&arena), Action::Move(_)));
        arena.fighters[1].spells[0].reach = 8.0;
        assert_eq!(decide(&arena), rushes);
        arena.fighters[1].spells[0].reach = 1.0;
        arena.fighters[1].position.x = 8.6;
        assert_eq!(decide(&arena), rushes);
        arena.fighters[1].position.x = 10.0;
        // A pillar or a fighter would stop it.
        arena.pillars = vec![Pillar {
            x: 7.5,
            y: 5.0,
            radius: 0.5,
        }];
        assert!(matches!(decide(&arena), Action::Move(_)));
        arena.pillars.clear();
        // So would a mine, but it does not know of another's trap.
        arena.fighters[1].spells[0].mine = true;
        arena.mines.push(Mine {
            position: Vec2::new(7.5, 5.0),
            owner: FighterId(1),
            spell: 0,
            armed_at: 0,
            gone_at: 900,
        });
        assert!(matches!(decide(&arena), Action::Move(_)));
        // Even one it would strike from.
        arena.mines[0].position.x = 8.8;
        assert!(matches!(decide(&arena), Action::Move(_)));
        arena.fighters[1].spells[0].trap = Some(TrapData {
            ticks: 30,
            damage_percent: 0,
        });
        assert_eq!(decide(&arena), rushes);
    }

    #[test]
    fn a_fighter_that_rushes_does_not_keep_away_like_a_shooter() {
        let mut me = test_fighter(0, 5.0, 5.0);
        (me.spells[0].rushes, me.spells[0].reach) = (Some(1.0), 5.0);
        me.cooldowns[0] = 10;
        let arena = Arena::new(20.0, 20.0, vec![me, test_fighter(1, 7.5, 5.0)], 0);
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(2.5, 0.0))
        );
    }

    #[test]
    fn pulls_a_held_target_only_to_strike_it_from_closer() {
        let mut me = test_fighter(0, 5.0, 5.0);
        let mut pull = me.spells[0].clone();
        (pull.pulls, pull.range, pull.reach, pull.power) = (true, Range::Ranged, 8.0, 0);
        me.spells.push(pull);
        me.cooldowns.push(0);
        let fighters = vec![me, test_fighter(1, 11.0, 5.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        let decide = |arena: &Arena| UtilityAi.decide(arena, FighterId(0));
        let pulls = Action::Cast {
            spell: 1,
            target: FighterId(1),
        };
        let closes_in = Action::Move(Vec2::new(6.0, 0.0));
        // Free, it cannot be pulled, whose reach does not keep the fighter back either.
        assert_eq!(decide(&arena), closes_in);
        arena.fighters[1].effects.push(Lasting {
            effect: Effect::Trapped { damage_percent: 0 },
            ticks_left: 30,
        });
        assert_eq!(decide(&arena), pulls);
        // Its blow ready only once the target is free, or too dear: nothing to pull for.
        arena.fighters[0].cooldowns[0] = 30;
        assert_eq!(decide(&arena), closes_in);
        arena.fighters[0].cooldowns[0] = 29;
        assert_eq!(decide(&arena), pulls);
        arena.fighters[0].spells[0].cost.endurance = 51;
        assert_eq!(decide(&arena), closes_in);
        arena.fighters[0].spells[0].cost.endurance = 10;
        arena.fighters[0].cooldowns = vec![0, 10];
        assert_eq!(decide(&arena), closes_in);
        // Stopped by a fighter out of its blow's reach: no use either.
        arena.fighters[0].cooldowns[1] = 0;
        let mut between = test_fighter(2, 9.0, 5.8);
        between.stunned_ticks = 10;
        arena.fighters.push(between);
        assert!(matches!(decide(&arena), Action::Move(_)));
        arena.fighters.pop();
        // Already in reach, it strikes.
        arena.fighters[1].position.x = 6.8;
        assert_eq!(decide(&arena), hit());
    }

    fn shipped_classes() -> DesignData {
        DesignData::load().unwrap()
    }

    #[test]
    fn picks_the_strongest_ready_spell() {
        let data = shipped_classes();
        let gladiator = &data.classes[0];
        let fighters = vec![
            Fighter::new(
                FighterId(0),
                ClassId(0),
                gladiator,
                STATS,
                Vec2::new(5.0, 5.0),
            ),
            Fighter::new(
                FighterId(1),
                ClassId(0),
                gladiator,
                STATS,
                Vec2::new(6.5, 5.0),
            ),
        ];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        // Spell 2 (power 250) beats spell 1 (130), which beats spell 0 (70).
        let cast = |spell| Action::Cast {
            spell,
            target: FighterId(1),
        };
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), cast(2));
        arena.fighters[0].cooldowns[2] = 1;
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), cast(1));
    }

    #[test]
    fn strikes_with_its_weapon_only_once_it_can_pay_for_no_spell() {
        let data = shipped_classes();
        let gladiator = &data.classes[0];
        let fighters = [5.0, 6.5]
            .into_iter()
            .zip(0..)
            .map(|(x, id)| {
                Fighter::new(
                    FighterId(id),
                    ClassId(0),
                    gladiator,
                    STATS,
                    Vec2::new(x, 5.0),
                )
            })
            .collect();
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        let auto = arena.fighters[0].auto_attack.unwrap();
        assert_eq!(auto, 3);
        // Every spell on cooldown but affordable: it waits.
        arena.fighters[0].cooldowns[..3].fill(10);
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
        // Too tired for its cheapest spell (5 endurance): it strikes with its sword.
        arena.fighters[0].endurance.current = 4;
        let strike = Action::Cast {
            spell: auto,
            target: FighterId(1),
        };
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), strike);
    }

    #[test]
    fn strikes_with_its_weapon_when_no_affordable_spell_is_of_use() {
        let data = shipped_classes();
        let floor = data.combat.arenas.get(crate::combat::ArenaKind::Narrow);
        let class = &data.classes[1];
        let fighters = [2.0, 3.5]
            .into_iter()
            .zip(0..)
            .map(|(x, id)| Fighter::new(FighterId(id), ClassId(1), class, STATS, Vec2::new(x, 3.0)))
            .collect();
        let mut arena = Arena::new(8.0, 6.0, fighters, 0)
            .with_rules(&data.combat)
            .with_layout(floor, crate::combat::Element::Stone);
        let me = &mut arena.fighters[0];
        let auto = me.auto_attack.unwrap();
        // Too tired to gather or throw, its mine affordable but the target in its blast:
        // nothing else to do but strike with its dagger.
        me.endurance.current = 4;
        assert!(me.can_afford(2));
        let strike = Action::Cast {
            spell: auto,
            target: FighterId(1),
        };
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), strike);
        // Farther, the mine is of use again: it lays it rather than strike.
        arena.fighters[1].position = Vec2::new(6.0, 3.0);
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Cast {
                spell: 2,
                target: FighterId(1)
            }
        );
    }

    #[test]
    fn a_caught_shooter_strikes_with_its_weapon_between_its_spells() {
        let data = shipped_classes();
        let fighter = |class: u32, x: f64, id: u32| {
            let data = &data.classes[usize::try_from(class).unwrap()];
            Fighter::new(
                FighterId(id),
                ClassId(class),
                data,
                STATS,
                Vec2::new(x, 10.0),
            )
        };
        // A hunter with a gladiator, 1 m of reach, at its side.
        let fighters = vec![fighter(2, 5.0, 0), fighter(0, 6.5, 1)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        let me = &mut arena.fighters[0];
        let auto = me.auto_attack.unwrap();
        me.cooldowns[..auto].fill(10);
        assert!((0..auto).all(|s| me.can_afford(s)));
        let strike = Action::Cast {
            spell: auto,
            target: FighterId(1),
        };
        // Every spell cooling down: it shoots with its bow rather than wait.
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), strike);
        // Out of the gladiator's threat (its reach plus THREAT_MARGIN), it keeps away.
        arena.fighters[1].position = Vec2::new(9.0, 10.0);
        assert!(matches!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(_)
        ));
        // Against an enemy of the same reach, nobody is caught: it waits, as before.
        let fighters = vec![fighter(2, 5.0, 0), fighter(2, 6.5, 1)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        arena.fighters[0].cooldowns[..auto].fill(10);
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
    }

    /// Fighter 0 at (`x`, 5) with `hp` left, against fighter 1 touching it on its right.
    fn face_to_face(x: f64, hp: u32, condition: Condition) -> Arena {
        let mut me = test_fighter(0, x, 5.0);
        me.hp = hp;
        me.condition = condition;
        let fighters = vec![me, test_fighter(1, x + 1.5, 5.0)];
        Arena::new(20.0, 20.0, fighters, 0)
    }

    fn fearful() -> Condition {
        Condition {
            personality: Personality {
                boldness: TraitValue::new(0),
                ..Personality::neutral()
            },
            ..Condition::default()
        }
    }

    fn hit() -> Action {
        Action::Cast {
            spell: 0,
            target: FighterId(1),
        }
    }

    #[test]
    fn fear_is_zero_when_neutral_and_grows_with_timidity_injuries_illness_and_fatigue() {
        use crate::fighter::illness::Illness;
        use crate::fighter::injury::{Injury, Location, Severity, Side};

        assert!(fear(&Condition::default()).abs() < f64::EPSILON);
        assert!((fear(&fearful()) - 0.75).abs() < 1e-9);
        let bold = Personality {
            boldness: TraitValue::new(80),
            ..Personality::neutral()
        };
        let worn = Condition {
            personality: bold,
            form: Form::new(0),
            injuries: vec![Injury {
                location: Location::Leg(Side::Left),
                severity: Severity::Medium,
                weeks_left: 3,
            }],
            illness: Some(Illness {
                level: IllnessLevel::Moderate,
                weeks_left: 3,
            }),
            ..Condition::default()
        };
        // 0.2 (form 0) + 0.15 (one injury) + 0.2 (moderate illness) - 0.45 (boldness).
        assert!((fear(&worn) - 0.1).abs() < 1e-9);
        assert!(
            fear(&Condition {
                morale: Morale::new(0),
                ..worn.clone()
            }) > fear(&worn)
        );
    }

    #[test]
    fn a_fearful_hurt_fighter_backs_away() {
        let arena = face_to_face(5.0, 30, fearful());
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(-1.5, 0.0))
        );
        // Unhurt, or neutral, it fights.
        let arena = face_to_face(5.0, 100, fearful());
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), hit());
        let arena = face_to_face(5.0, 30, Condition::default());
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), hit());
    }

    #[test]
    fn an_injured_and_ill_fighter_backs_away_too() {
        use crate::fighter::illness::Illness;
        use crate::fighter::injury::{Injury, Location, Severity, Side};

        let injury = Injury {
            location: Location::Arm(Side::Right),
            severity: Severity::Severe,
            weeks_left: 6,
        };
        let condition = Condition {
            injuries: vec![injury; 3],
            illness: Some(Illness {
                level: IllnessLevel::Severe,
                weeks_left: 6,
            }),
            ..Condition::default()
        };
        let arena = face_to_face(5.0, 30, condition);
        assert!(matches!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(_)
        ));
    }

    #[test]
    fn a_fearful_fighter_stops_backing_away_once_no_blow_has_landed_for_a_while() {
        let mut arena = face_to_face(5.0, 30, fearful());
        arena.tick = STANDOFF_TICKS;
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), hit());
        arena.last_blow = 1;
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(-1.5, 0.0))
        );
    }

    #[test]
    fn a_shooter_steps_aside_from_the_pillar_hiding_its_target() {
        // A straight shot and one over pillars, cooling down, reaching as far as the
        // target's: it neither kites nor walks into the target's reach.
        let shooter = |id, x| {
            let mut f = test_fighter(id, x, 10.0);
            (f.spells[0].range, f.spells[0].reach) = (Range::Ranged, 8.0);
            let mut over = f.spells[0].clone();
            over.over_obstacles = true;
            f.spells.push(over);
            f.cooldowns = vec![0, 30];
            f
        };
        let fighters = vec![shooter(0, 5.0), shooter(1, 12.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), hit());
        arena.pillars = vec![Pillar {
            x: 8.5,
            y: 10.2,
            radius: 1.0,
        }];
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(0.0, -7.0))
        );
        // Against the wall on that side, the other way.
        for f in &mut arena.fighters {
            f.position.y = 1.5;
        }
        arena.pillars[0].y = 1.7;
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(0.0, 7.0))
        );
    }

    /// Where a shooter at `from` goes with `pillars` between it and its target at `to`, its
    /// straight shot ready and one over pillars cooling down.
    fn step_aside(from: Vec2, to: Vec2, pillars: &[(f64, f64)]) -> Action {
        let shooter = |id, at: Vec2| {
            let mut f = test_fighter(id, at.x, at.y);
            (f.spells[0].range, f.spells[0].reach) = (Range::Ranged, 8.0);
            let mut over = f.spells[0].clone();
            over.over_obstacles = true;
            f.spells.push(over);
            f.cooldowns = vec![0, 30];
            f
        };
        let mut arena = Arena::new(20.0, 20.0, vec![shooter(0, from), shooter(1, to)], 0);
        arena.pillars = pillars
            .iter()
            .map(|&(x, y)| Pillar { x, y, radius: 1.0 })
            .collect();
        UtilityAi.decide(&arena, FighterId(0))
    }

    #[test]
    fn a_shooter_steps_to_the_side_the_pillar_covers_least_whatever_the_line_of_fire() {
        // Straight down the arena, the pillar a little to the right, then to the left.
        let (from, to) = (Vec2::new(10.0, 15.0), Vec2::new(10.0, 8.0));
        let left = Action::Move(Vec2::new(-7.0, 0.0));
        let right = Action::Move(Vec2::new(7.0, 0.0));
        assert_eq!(step_aside(from, to, &[(10.2, 11.5)]), left);
        assert_eq!(step_aside(from, to, &[(9.8, 11.5)]), right);
        // Slantwise, the pillar above the line, then below it.
        let (from, to) = (Vec2::new(5.0, 5.0), Vec2::new(11.0, 8.0));
        let below = Action::Move(Vec2::new(3.0, -6.0));
        let above = Action::Move(Vec2::new(-3.0, 6.0));
        assert_eq!(step_aside(from, to, &[(8.0, 6.7)]), below);
        assert_eq!(step_aside(from, to, &[(8.0, 6.3)]), above);
        // Right on the line, both sides are as good: always the same one.
        let (from, to) = (Vec2::new(5.0, 10.0), Vec2::new(12.0, 10.0));
        let up = Action::Move(Vec2::new(0.0, 7.0));
        assert_eq!(step_aside(from, to, &[(8.5, 10.0)]), up);
        // Along the left wall, no room on that side: the other one.
        let (from, to) = (Vec2::new(1.5, 15.0), Vec2::new(1.5, 8.0));
        assert_eq!(step_aside(from, to, &[(1.7, 11.5)]), right);
    }

    #[test]
    fn a_shooter_steps_aside_from_the_nearest_of_two_pillars() {
        // The far pillar alone would send it to the other side.
        let (from, to) = (Vec2::new(15.0, 10.0), Vec2::new(8.0, 10.0));
        let (near, far) = ((13.0, 10.2), (10.0, 9.8));
        let down = Action::Move(Vec2::new(0.0, -7.0));
        let up = Action::Move(Vec2::new(0.0, 7.0));
        assert_eq!(step_aside(from, to, &[far]), up);
        assert_eq!(step_aside(from, to, &[far, near]), down);
        let (from, to) = (Vec2::new(10.0, 15.0), Vec2::new(10.0, 8.0));
        let (near, far) = ((10.2, 13.0), (9.8, 10.0));
        let left = Action::Move(Vec2::new(-7.0, 0.0));
        let right = Action::Move(Vec2::new(7.0, 0.0));
        assert_eq!(step_aside(from, to, &[far]), right);
        assert_eq!(step_aside(from, to, &[far, near]), left);
    }

    #[test]
    fn a_fighter_steps_aside_only_for_a_shot_in_reach_that_a_pillar_stops() {
        // A long melee blow cooling down on both sides: the pillar hides nothing from it.
        let fighter = |id, x| {
            let mut f = test_fighter(id, x, 10.0);
            f.spells[0].reach = 8.0;
            f.cooldowns[0] = 30;
            f
        };
        let mut arena = Arena::new(20.0, 20.0, vec![fighter(0, 5.0), fighter(1, 12.0)], 0);
        arena.pillars = vec![Pillar {
            x: 8.5,
            y: 10.2,
            radius: 1.0,
        }];
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
        // Nor from a shot too short to reach the target, or a mine.
        let me = &mut arena.fighters[0];
        let mut shot = me.spells[0].clone();
        (shot.range, shot.reach) = (Range::Ranged, 3.0);
        me.spells.push(shot);
        me.cooldowns.push(30);
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
        let shot = &mut arena.fighters[0].spells[1];
        (shot.reach, shot.mine) = (8.0, true);
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
        arena.fighters[0].spells[1].mine = false;
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(0.0, -7.0))
        );
    }

    #[test]
    fn a_fearful_fighter_still_takes_a_killing_blow() {
        let mut arena = face_to_face(5.0, 30, fearful());
        arena.fighters[1].hp = 5;
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), hit());
    }

    #[test]
    fn a_cornered_fighter_fights() {
        let arena = face_to_face(RADIUS, 30, fearful());
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), hit());
    }

    #[test]
    fn a_fearful_fighter_that_cannot_get_out_of_reach_closes_in() {
        // Against a wall, a shooter 3.5 m away reaching 8 m: it closes in rather than
        // wait there to be shot.
        let mut arena = face_to_face(RADIUS, 30, fearful());
        arena.fighters[1].position = Vec2::new(5.0, 5.0);
        arena.fighters[1].spells[0].reach = 8.0;
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(4.5, 0.0))
        );
        // Too little room behind to get 9 m away: the same.
        arena.fighters[0].position = Vec2::new(4.0, 5.0);
        arena.fighters[1].position = Vec2::new(8.0, 5.0);
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(4.0, 0.0))
        );
        // Room enough: it backs away.
        arena.fighters[0].position = Vec2::new(16.0, 5.0);
        arena.fighters[1].position = Vec2::new(19.0, 5.0);
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(-3.0, 0.0))
        );
    }

    #[test]
    fn a_bold_fighter_steps_in_while_its_spells_cool_down() {
        let aggressive = Condition {
            personality: Personality {
                boldness: TraitValue::new(100),
                ..Personality::neutral()
            },
            ..Condition::default()
        };
        let mut arena = face_to_face(5.0, 100, aggressive);
        arena.fighters[0].cooldowns[0] = 10;
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(1.5, 0.0))
        );
    }

    #[test]
    fn a_berserker_fears_nothing_and_steps_in_once_hurt() {
        let berserker = Condition {
            personality: Personality {
                temperament: Temperament::Berserker,
                boldness: TraitValue::new(0),
                ..Personality::neutral()
            },
            ..Condition::default()
        };
        assert!(fear(&berserker).abs() < f64::EPSILON);
        // As timid as can be: unhurt it waits for its spell, hurt it steps in.
        let mut arena = face_to_face(5.0, 100, berserker.clone());
        arena.fighters[0].cooldowns[0] = 10;
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
        arena.fighters[0].hp = 10;
        assert_eq!(
            UtilityAi.decide(&arena, FighterId(0)),
            Action::Move(Vec2::new(1.5, 0.0))
        );
    }

    fn retiarius(loadout: usize, gap: f64) -> Arena {
        facing("retiaire", loadout, 0, gap)
    }

    /// A fighter of the class `key` in `loadout` at (5, 5), `gap` meters from one of the
    /// class `opponent` to its right, on a bare floor.
    fn facing(key: &str, loadout: usize, opponent: usize, gap: f64) -> Arena {
        let data = shipped_classes();
        let class = data.classes.iter().position(|c| c.key == key);
        let class = class.expect("a shipped class");
        let fighter = |id: u32, class: usize, loadout, x| {
            let id_of_class = ClassId(u32::try_from(class).unwrap());
            let data = (&data.classes[class], loadout);
            Fighter::in_loadout(FighterId(id), id_of_class, data, STATS, Vec2::new(x, 5.0))
        };
        let fighters = vec![
            fighter(0, class, loadout, 5.0),
            fighter(1, opponent, 0, 5.0 + gap + 2.0 * RADIUS),
        ];
        Arena::new(20.0, 20.0, fighters, 0)
    }

    /// The spell in a slot, cast on the fighter faced: for a retiarius, its net, its
    /// loadout's blow, its pull.
    fn at_opponent(spell: usize) -> Action {
        Action::Cast {
            spell,
            target: FighterId(1),
        }
    }

    fn hold(arena: &mut Arena, ticks_left: u32) {
        arena.fighters[1].effects = vec![Lasting {
            effect: Effect::Trapped { damage_percent: 25 },
            ticks_left,
        }];
    }

    #[test]
    fn a_pugilist_rushes_from_afar_then_stays_in_contact() {
        let decide = |arena: &Arena| UtilityAi.decide(arena, FighterId(0));
        for loadout in 0..2 {
            // A gladiator, then a hunter, who outranges it.
            for opponent in [0, 2] {
                // Out of its rush's reach, it closes in; within, it rushes.
                let far = decide(&facing("pugiliste", loadout, opponent, 6.0));
                assert!(matches!(far, Action::Move(to) if to.x > 0.0), "{far:?}");
                let mut arena = facing("pugiliste", loadout, opponent, 4.5);
                assert_eq!(decide(&arena), at_opponent(2));
                // Its rush spent, it walks the rest of the way.
                arena.fighters[0].cooldowns[2] = 200;
                let closer = decide(&arena);
                assert!(
                    matches!(closer, Action::Move(to) if to.x > 0.0),
                    "{closer:?}"
                );
                // In contact, its strongest blow, then the other, then it holds its ground.
                let mut arena = facing("pugiliste", loadout, opponent, 0.5);
                assert_eq!(decide(&arena), at_opponent(1));
                arena.fighters[0].cooldowns[1] = 100;
                assert_eq!(decide(&arena), at_opponent(0));
                arena.fighters[0].cooldowns.fill(100);
                let waits = decide(&arena);
                assert!(
                    !matches!(waits, Action::Move(to) if to.x < 0.0),
                    "{waits:?} instead of staying in contact"
                );
            }
        }
    }

    #[test]
    fn a_retiarius_nets_from_afar_then_walks_to_its_trident_s_reach() {
        let mut arena = retiarius(0, 4.5);
        let decide = |arena: &Arena| UtilityAi.decide(arena, FighterId(0));
        let closes_in = Action::Move(Vec2::new(5.5, 0.0));
        assert_eq!(decide(&arena), at_opponent(0));
        // Time to walk there: pulling the gladiator in would give it its blows back.
        hold(&mut arena, 75);
        assert_eq!(decide(&arena), closes_in);
        // Too late to walk 2 m at 3 m/s: it pulls.
        hold(&mut arena, 15);
        assert_eq!(decide(&arena), at_opponent(2));
        // In its trident's reach, it strikes rather than throw its net.
        assert_eq!(decide(&retiarius(0, 2.4)), at_opponent(1));
    }

    #[test]
    fn a_retiarius_with_a_dagger_nets_then_pulls_its_target_in() {
        let mut arena = retiarius(1, 4.5);
        let decide = |arena: &Arena| UtilityAi.decide(arena, FighterId(0));
        assert_eq!(decide(&arena), at_opponent(0));
        hold(&mut arena, 75);
        assert_eq!(decide(&arena), at_opponent(2));
        arena.fighters[1].position.x = 6.0;
        assert_eq!(decide(&arena), at_opponent(1));
    }

    #[test]
    fn a_retiarius_out_of_nets_closes_in_to_its_trident_and_keeps_that_distance() {
        let mut arena = retiarius(0, 4.5);
        arena.fighters[0].cooldowns[0] = 100;
        let closes_in = Action::Move(Vec2::new(5.5, 0.0));
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), closes_in);
        // Nothing ready, the gladiator just out of its own reach: it steps back.
        let mut arena = retiarius(0, 2.4);
        arena.fighters[0].cooldowns.fill(100);
        let away = UtilityAi.decide(&arena, FighterId(0));
        assert!(
            matches!(away, Action::Move(to) if to.x < 0.0),
            "{away:?} instead of stepping back"
        );
    }

    #[test]
    fn a_net_is_worth_a_share_of_the_best_blow_ready_before_it_lets_go() {
        let mut arena = retiarius(0, 4.5);
        let net = |arena: &Arena| score_of(arena, at_opponent(0));
        let me = &arena.fighters[0];
        let blow = cast_value(me, &arena.fighters[1], &me.spells[1], &arena);
        assert!(blow > 0.0);
        let hit = f64::from(spell_hit_percent(
            me,
            &arena.fighters[1].stats,
            &me.spells[0],
            &arena.accuracy,
        ));
        assert_close(net(&arena), HOLD_VALUE * blow * hit / 100.0);
        // No blow ready in time: it closes in instead.
        arena.fighters[0].cooldowns = vec![0, 75, 0, 75];
        let closes_in = Action::Move(Vec2::new(5.5, 0.0));
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), closes_in);
        arena.fighters[0].cooldowns = vec![0, 74, 0, 75];
        assert!(net(&arena) > 0.0);
    }

    #[test]
    fn a_showman_waits_for_its_strongest_spell() {
        let data = shipped_classes();
        let gladiator = &data.classes[0];
        let fighter = |id, x| {
            Fighter::new(
                FighterId(id),
                ClassId(0),
                gladiator,
                STATS,
                Vec2::new(x, 5.0),
            )
        };
        let mut arena = Arena::new(20.0, 20.0, vec![fighter(0, 5.0), fighter(1, 6.5)], 0);
        arena.fighters[0].cooldowns[2] = 30;
        let cast = |spell| Action::Cast {
            spell,
            target: FighterId(1),
        };
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), cast(1));
        arena.fighters[0].condition.personality.ego = TraitValue::new(100);
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), Action::Wait);
        // Too long to wait for: the showman hits now.
        arena.fighters[0].cooldowns[2] = 100;
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), cast(1));
    }

    /// The move fighter 0 considers, if any, with its score.
    fn considered_move(arena: &Arena) -> Option<(Vec2, f64)> {
        score_actions(arena, FighterId(0))
            .into_iter()
            .find_map(|(action, score)| match action {
                Action::Move(direction) => Some((direction, score)),
                _ => None,
            })
    }

    /// The score fighter 0 gives to `action`.
    fn score_of(arena: &Arena, action: Action) -> f64 {
        let scored = score_actions(arena, FighterId(0));
        scored.iter().find(|(a, _)| *a == action).unwrap().1
    }

    fn assert_close(value: f64, expected: f64) {
        assert!((value - expected).abs() < 1e-9, "{value}, not {expected}");
    }

    fn bold() -> Condition {
        Condition {
            personality: Personality {
                boldness: TraitValue::new(100),
                ..Personality::neutral()
            },
            ..Condition::default()
        }
    }

    #[test]
    fn retreat_scores_fear_times_the_hp_lost() {
        let arena = face_to_face(5.0, 30, fearful());
        // Fear 0.75, 70 % of its HP lost.
        let (_, score) = considered_move(&arena).unwrap();
        assert_close(score, 0.75 * 0.7 * RETREAT_WEIGHT);
    }

    #[test]
    fn a_retreat_needs_room_to_leave_the_threat_only() {
        // 1.5 m from an enemy threatening up to 2 m, 1 m before the wall: enough.
        let mut arena = face_to_face(RADIUS + 1.0, 30, fearful());
        arena.fighters[1].position.x = RADIUS + 3.5;
        let (direction, _) = considered_move(&arena).unwrap();
        assert_eq!(direction, Vec2::new(-2.5, 0.0));
    }

    #[test]
    fn a_retreat_is_considered_only_above_its_least_score() {
        use crate::fighter::illness::Illness;

        let ill = Condition {
            illness: Some(Illness {
                level: IllnessLevel::Mild,
                weeks_left: 1,
            }),
            ..Condition::default()
        };
        // Fear 0.1: half its HP lost scores just `RETREAT_MIN`.
        let arena = face_to_face(5.0, 50, ill.clone());
        assert_eq!(considered_move(&arena), None);
        let arena = face_to_face(5.0, 49, ill);
        assert!(considered_move(&arena).is_some());
    }

    #[test]
    fn nobody_backs_away_in_the_final() {
        use crate::melee::EliminationRules;

        let arena = face_to_face(5.0, 30, fearful()).with_elimination(EliminationRules {
            every_ticks: 100,
            out: vec![1],
            final_fighters: 2,
        });
        assert!(!in_danger(&arena, &arena.fighters[0]));
        assert_eq!(UtilityAi.decide(&arena, FighterId(0)), hit());
    }

    #[test]
    fn a_shooter_backs_away_only_with_no_spell_ready_and_a_longer_reach_than_the_threat() {
        let mut arena = face_to_face(10.0, 100, Condition::default());
        arena.fighters[0].spells[0].reach = 8.0;
        assert_eq!(considered_move(&arena), None);
        arena.fighters[0].cooldowns[0] = 10;
        assert!(considered_move(&arena).is_some());
        // The enemy threatens as far as it reaches.
        arena.fighters[0].spells[0].reach = 1.0 + THREAT_MARGIN;
        assert_eq!(considered_move(&arena), None);
    }

    #[test]
    fn closes_in_only_from_beyond_its_reach() {
        let mut arena = face_to_face(5.0, 100, Condition::default());
        arena.fighters[0].cooldowns[0] = 10;
        // 1 m between them, its very reach.
        arena.fighters[1].position.x = 7.0;
        assert_eq!(considered_move(&arena), None);
        arena.fighters[1].position.x = 7.1;
        assert!(considered_move(&arena).is_some());
    }

    #[test]
    fn a_fighter_presses_by_its_boldness_while_no_spell_is_ready_and_there_is_room() {
        // A spell ready: it has better to do.
        let mut arena = face_to_face(5.0, 100, bold());
        assert_eq!(considered_move(&arena), None);
        arena.fighters[0].cooldowns[0] = 10;
        let (_, score) = considered_move(&arena).unwrap();
        assert_close(score, PRESS_SCORE);
        // Already touching: nothing left to press.
        arena.fighters[1].position.x = 6.0;
        assert_eq!(considered_move(&arena), None);
        // Neither bold nor timid: it does not press.
        let mut arena = face_to_face(5.0, 100, Condition::default());
        arena.fighters[0].cooldowns[0] = 10;
        assert_eq!(considered_move(&arena), None);
    }

    /// Fighter 0 at (5, 5), a neutral one 0.5 m from the enemy on its right, and a mine
    /// of `owner` at `mine`, armed at tick 30: a trap if `trap`.
    fn beside_a_mine(owner: u32, mine: Vec2, trap: bool) -> Arena {
        use crate::combat::MineRules;
        use crate::design_data::TrapData;

        let mut arena = face_to_face(5.0, 100, Condition::default());
        arena.mine_rules = MineRules {
            arm_ticks: 30,
            life_ticks: 900,
            radius: 0.3,
            blast_radius: 1.5,
            max_per_fighter: 3,
        };
        let layer = &mut arena.fighters[usize::try_from(owner).unwrap()];
        layer.spells[0].trap = trap.then_some(TrapData {
            ticks: 90,
            damage_percent: 50,
        });
        arena.mines.push(Mine {
            position: mine,
            owner: FighterId(owner),
            spell: 0,
            armed_at: 30,
            gone_at: 900,
        });
        arena
    }

    #[test]
    fn steps_away_from_a_mine_in_its_blast_until_it_is_armed() {
        let mut arena = beside_a_mine(1, Vec2::new(5.0, 4.0), false);
        // Away from the mine, not from the enemy.
        let away = Some(Vec2::new(0.0, 1.0));
        let direction = |arena: &Arena| considered_move(arena).map(|(d, _)| d);
        assert_eq!(direction(&arena), away);
        arena.tick = 29;
        assert_eq!(direction(&arena), away);
        // Armed: too late to step away.
        arena.tick = 30;
        assert_eq!(direction(&arena), None);
        // Out of its blast.
        let arena = beside_a_mine(1, Vec2::new(5.0, 3.0), false);
        assert_eq!(direction(&arena), None);
    }

    #[test]
    fn steps_away_from_its_own_trap_within_its_bite_but_sees_no_other() {
        // It bites within 0.3 m of a fighter's edge: 0.8 m from its center.
        let near = Vec2::new(5.0, 4.5);
        let (direction, _) = considered_move(&beside_a_mine(0, near, true)).unwrap();
        assert_eq!(direction, Vec2::new(0.0, 0.5));
        let arena = beside_a_mine(0, Vec2::new(5.0, 4.0), true);
        assert_eq!(considered_move(&arena), None);
        let arena = beside_a_mine(1, near, true);
        assert_eq!(considered_move(&arena), None);
    }

    #[test]
    fn a_cast_scores_the_hp_share_of_all_its_blows_times_the_chance_to_hit() {
        let mut arena = face_to_face(5.0, 100, Condition::default()).with_accuracy(
            crate::combat::AccuracyRules {
                even_percent: 50,
                min_percent: 0,
                max_percent: 100,
            },
        );
        arena.fighters[0].spells[0].blows = 3;
        // Three blows of 10 out of 100 HP, one chance in two.
        assert_close(score_of(&arena, hit()), 0.15);
    }

    #[test]
    fn gathering_scores_the_best_spell_that_costs_elements() {
        use crate::combat::{ArenaLayout, Element};
        use crate::fighter::test_thrower;

        let floor = ArenaLayout {
            width: 20.0,
            height: 20.0,
            speed_percent: 100,
            pillars: Vec::new(),
            door: Vec2::new(10.0, 0.0),
        };
        let mut me = test_thrower(0, 5.0, 5.0);
        // A far stronger strike, out of reach, which gathering does not pay for.
        me.spells[0].power = 1000;
        let fighters = vec![me, test_fighter(1, 10.0, 5.0)];
        let arena = Arena::new(20.0, 20.0, fighters, 0).with_layout(&floor, Element::Stone);
        let gather = Action::Cast {
            spell: 1,
            target: FighterId(0),
        };
        // The throw of stone takes 20 of 100 HP.
        assert_close(score_of(&arena, gather), 0.2 * GATHER_VALUE);
    }

    #[test]
    fn a_showman_waits_only_as_long_as_its_ego_for_a_share_of_the_spell() {
        let showman = Condition {
            personality: Personality {
                ego: TraitValue::new(75),
                ..Personality::neutral()
            },
            ..Condition::default()
        };
        let mut arena = face_to_face(5.0, 100, showman);
        // Half the ego there can be above neutral: half of `SHOW_WAIT_TICKS`.
        for (cooldown, value) in [(0, 0.0), (1, 0.09), (30, 0.09), (31, 0.0)] {
            arena.fighters[0].cooldowns[0] = cooldown;
            assert_close(score_of(&arena, Action::Wait), value);
        }
    }

    #[test]
    fn room_is_measured_along_the_direction_to_the_first_wall() {
        let arena = |x, y| Arena::new(20.0, 20.0, vec![test_fighter(0, x, y)], 0);
        let room = |x, y, direction| {
            let arena = arena(x, y);
            room(&arena, &arena.fighters[0], direction)
        };
        // 1 m before the right wall then the left one, walked at 3 for 4 sideways.
        assert_close(room(18.5, 5.0, Vec2::new(3.0, 4.0)), 1.0 / 0.6);
        assert_close(room(1.5, 15.0, Vec2::new(-3.0, -4.0)), 1.0 / 0.6);
        assert_close(room(5.0, 5.0, Vec2::new(0.0, 0.0)), 0.0);
    }

    #[test]
    fn a_shooter_backs_away_at_the_smallest_turn_with_room() {
        // Fighter 0, `right` and `up` meters before the corner's walls.
        let kite = |right: f64, up: f64, away| {
            let me = test_fighter(0, 20.0 - RADIUS - right, 20.0 - RADIUS - up);
            let arena = Arena::new(20.0, 20.0, vec![me], 0);
            kite_direction(&arena, &arena.fighters[0], away)
        };
        let cos_30 = KITE_TURNS[1].0;
        // Towards the right wall, the upper one closing the turns that way: 30, 60 then
        // 90 degrees down as the wall gets closer.
        let right = Vec2::new(1.0, 0.0);
        assert_eq!(kite(5.0, 0.9, right), Some(right));
        assert_eq!(kite(1.8, 0.9, right), Some(Vec2::new(cos_30, -0.5)));
        assert_eq!(kite(1.2, 0.9, right), Some(Vec2::new(0.5, -cos_30)));
        assert_eq!(kite(0.5, 0.9, right), Some(Vec2::new(0.0, -1.0)));
        // Towards the upper wall, far from the others: 30 degrees to the left.
        let up = Vec2::new(0.0, 1.0);
        assert_eq!(kite(10.0, 1.8, up), Some(Vec2::new(-0.5, cos_30)));
    }

    #[test]
    fn the_first_of_equal_actions_wins() {
        assert_eq!(best(&[(hit(), 1.0), (Action::Wait, 1.0)]), hit());
    }

    #[test]
    fn aims_at_the_nearest_enemy_the_lowest_id_on_a_tie() {
        let nearest = |x1, x2| {
            let fighters = vec![
                test_fighter(0, 10.0, 5.0),
                test_fighter(1, x1, 5.0),
                test_fighter(2, x2, 5.0),
            ];
            let arena = Arena::new(20.0, 20.0, fighters, 0);
            nearest_enemy(&arena, &arena.fighters[0]).unwrap().id
        };
        assert_eq!(nearest(12.0, 15.0), FighterId(1));
        assert_eq!(nearest(15.0, 12.0), FighterId(2));
        assert_eq!(nearest(12.0, 8.0), FighterId(1));
    }

    #[test]
    fn a_duel_of_utility_ais_ends_with_a_death() {
        let data = shipped_classes();
        let fighters = vec![
            Fighter::new(
                FighterId(0),
                ClassId(0),
                &data.classes[0],
                STATS,
                Vec2::new(3.0, 10.0),
            ),
            Fighter::new(
                FighterId(1),
                ClassId(1),
                &data.classes[1],
                STATS,
                Vec2::new(17.0, 10.0),
            ),
        ];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        let mut ais: Vec<Box<dyn CombatAi>> = vec![Box::new(UtilityAi), Box::new(UtilityAi)];
        // One minute of fight at most.
        while arena.fighters.iter().all(Fighter::is_alive) && arena.tick < 1800 {
            tick(&mut arena, &mut ais);
        }
        assert!(
            arena.fighters.iter().any(|f| !f.is_alive()),
            "{:?}",
            arena.fighters.iter().map(|f| f.hp).collect::<Vec<_>>()
        );
    }
}
