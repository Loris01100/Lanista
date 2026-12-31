//! Casting: who strikes first, gathering and throwing, mines and traps, hits and their effects.

use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::formulas::{
    can_cast_on, chose_castable, edge_distance, of_use, pulled_to, rushed_to, spell_blocked,
    spell_damage, spell_hit_percent,
};
use super::rules::{DamageKind, Mine};
use super::{Arena, RADIUS, TICKS_PER_SECOND, Vec2, strike, wound};
use crate::ai::Action;
use crate::design_data::{AccuracyDrop, PoisonData, TrapData};
use crate::fighter::injury::{Location, roll_location};
use crate::fighter::{Effect, Fighter, FighterId, Lasting};
use crate::log::{Event, EventKind};

/// Order in which the fighters casting this tick strike: the fastest first, so of two
/// fighters killing each other on the same tick, the faster survives. Fighters of the
/// same speed are shuffled on the arena's generator, drawn only for such a tie.
fn cast_order(arena: &mut Arena) -> Vec<usize> {
    let fighters = &arena.fighters;
    let mut order: Vec<usize> = (0..fighters.len())
        .filter(|&i| fighters[i].is_free() && chose_castable(arena, &fighters[i]))
        .collect();
    order.sort_by_key(|&i| std::cmp::Reverse(fighters[i].stats.speed));
    for tie in order.chunk_by_mut(|&a, &b| fighters[a].stats.speed == fighters[b].stats.speed) {
        shuffle(&mut arena.rng, tie);
    }
    order
}

/// Shuffles `items` on `rng` (Fisher-Yates on u32 draws, the same on every platform).
pub(crate) fn shuffle<T>(rng: &mut ChaCha8Rng, items: &mut [T]) {
    for k in (1..items.len()).rev() {
        let Ok(top) = u32::try_from(k) else { continue };
        let j = rng.random_range(0..=top);
        items.swap(k, usize::try_from(j).unwrap_or(k));
    }
}

/// Casts the spell each fighter standing chose, if it is ready, affordable and the
/// target is standing and in reach, in `cast_order`; a cast fighter then waits for
/// its next decision. The spell hits with `hit_percent`, drawn only when below 100, and
/// lands on a part of the target's body drawn by `Arena::hits`; a cutting hit may then
/// sever it: the head, killing, or a limb, taking it out of the fight alive (`severs`);
/// the target dies at 0 HP, gives up at its surrender
/// threshold, or else may be stunned with `stun_chance`, drawn only above 0, staying
/// down for `StunRules::ticks`.
pub(super) fn cast_spells(arena: &mut Arena) {
    for i in cast_order(arena) {
        if let Some(spell) = ready_gather(arena, i) {
            gather(arena, i, spell);
        } else if let Some((spell, target, t)) = ready_cast(arena, i) {
            if arena.fighters[i].spells[spell].mine {
                lay(arena, i, spell, t);
            } else if arena.fighters[i].spells[spell].pulls {
                pull(arena, i, spell, t);
            } else if let Some(stop) = arena.fighters[i].spells[spell].rushes {
                rush(arena, i, (spell, stop), (target, t));
            } else {
                cast(arena, i, spell, (target, t));
            }
        }
    }
}

/// The gathering spell fighter `i` casts on itself (`SpellData::gathers`), if it may:
/// standing, the spell ready and affordable, on a floor with an element.
fn ready_gather(arena: &Arena, i: usize) -> Option<usize> {
    let caster = &arena.fighters[i];
    let Action::Cast { spell, target } = caster.action else {
        return None;
    };
    let ready = target == caster.id
        && arena.element.is_some()
        && caster.spells.get(spell).is_some_and(|s| s.gathers > 0)
        && caster.is_standing()
        && chose_castable(arena, caster);
    ready.then_some(spell)
}

/// Fighter `i` casts its gathering spell `spell`: what it gathers fills its reserve, up
/// to its max.
fn gather(arena: &mut Arena, i: usize, spell: usize) {
    let caster = &mut arena.fighters[i];
    let before = caster.elements.current;
    caster.elements.current = before
        .saturating_add(caster.spells[spell].gathers)
        .min(caster.elements.max);
    caster.spend(spell);
    caster.action = Action::Wait;
    let (fighter, amount) = (caster.id, caster.elements.current - before);
    arena.log.push(Event {
        tick: arena.tick,
        kind: EventKind::Gather {
            fighter,
            spell,
            amount,
        },
    });
}

/// Fighter `i` lays its `spell`'s mines (`SpellData::blows`): the first at the feet of
/// fighter `t`, each next one `blast_radius` and a mine's radius further aside, across
/// the caster's line, on the other side if that one is past the walls; past
/// `max_per_fighter`, its oldest mines are gone.
// ponytail: the mine falls on its target's feet; a free landing point when an AI needs one.
fn lay(arena: &mut Arena, i: usize, spell: usize, t: usize) {
    let (from, at) = (arena.fighters[i].position, arena.fighters[t].position);
    let caster = &mut arena.fighters[i];
    let blows = caster.spells[spell].blows.max(1);
    caster.spend(spell);
    caster.action = Action::Wait;
    let owner = caster.id;
    let (tick, rules) = (arena.tick, arena.mine_rules);
    let line = Vec2::new(at.x - from.x, at.y - from.y);
    let length = line.length();
    let side = if length > 0.0 {
        Vec2::new(-line.y / length, line.x / length)
    } else {
        Vec2::new(0.0, 1.0)
    };
    let (low, high) = arena.reachable();
    let inside = |p: Vec2| (low.x..=high.x).contains(&p.x) && (low.y..=high.y).contains(&p.y);
    for k in 0..blows {
        let offset = (rules.blast_radius + rules.radius) * f64::from(k);
        let aside =
            |sign: f64| Vec2::new(at.x + sign * side.x * offset, at.y + sign * side.y * offset);
        let position = Some(aside(1.0))
            .filter(|&p| inside(p))
            .unwrap_or_else(|| aside(-1.0));
        arena.mines.push(Mine {
            position,
            owner,
            spell,
            armed_at: tick.saturating_add(rules.arm_ticks),
            gone_at: tick.saturating_add(rules.life_ticks),
        });
    }
    while arena.mines.iter().filter(|m| m.owner == owner).count() > rules.max_per_fighter
        && let Some(oldest) = arena.mines.iter().position(|m| m.owner == owner)
    {
        arena.mines.remove(oldest);
    }
    arena.log.push(Event {
        tick,
        kind: EventKind::Lay {
            fighter: owner,
            spell,
        },
    });
}

/// Fighter `i` pulls fighter `t`, held, to itself (`pulled_to`): without a hit roll nor
/// damage, so nothing frees it.
fn pull(arena: &mut Arena, i: usize, spell: usize, t: usize) {
    let to = pulled_to(arena, &arena.fighters[i], &arena.fighters[t]);
    let caster = &mut arena.fighters[i];
    caster.spend(spell);
    caster.action = Action::Wait;
    let caster = caster.id;
    let target = &mut arena.fighters[t];
    target.position = to;
    let target = target.id;
    arena.log.push(Event {
        tick: arena.tick,
        kind: EventKind::Pull {
            caster,
            target,
            spell,
        },
    });
}

/// Fighter `i` rushes at the target (`rushed_to`) and strikes it with `spell` (`cast`) if
/// it ends within `stop` meters of it; stopped before, it has spent the spell for nothing.
fn rush(arena: &mut Arena, i: usize, (spell, stop): (usize, f64), (target, t): (FighterId, usize)) {
    let to = rushed_to(arena, &arena.fighters[i], &arena.fighters[t]);
    arena.fighters[i].position = to;
    let caster = &arena.fighters[i];
    let stopped = edge_distance(caster, &arena.fighters[t]) > stop;
    arena.log.push(Event {
        tick: arena.tick,
        kind: EventKind::Rush {
            caster: caster.id,
            target,
            spell,
            stopped,
        },
    });
    if stopped {
        let caster = &mut arena.fighters[i];
        caster.spend(spell);
        caster.action = Action::Wait;
    } else {
        cast(arena, i, spell, (target, t));
    }
}

/// Distance between two points, in meters.
pub(super) fn distance(a: Vec2, b: Vec2) -> f64 {
    Vec2::new(b.x - a.x, b.y - a.y).length()
}

/// Mines whose time is up are gone; an armed mine touched by a fighter standing blasts
/// (`blast`), or, a trap, catches the first of them (`spring`): a fighter down neither
/// sets one off nor is hit. They go off in the order they were laid, so in `cast_order`;
/// once the fight is over (`Arena::is_over`), the others no longer do, as a fighter down
/// no longer casts: of two fighters whose mines would kill each other on the same tick,
/// the one whose mine went off first wins, instead of both dying.
pub(super) fn blast_mines(arena: &mut Arena) {
    let tick = arena.tick;
    arena.mines.retain(|m| tick < m.gone_at);
    let reach = RADIUS + arena.mine_rules.radius;
    let mut k = 0;
    while k < arena.mines.len() && !arena.is_over() {
        let mine = arena.mines[k];
        let trap = arena.trap_of(&mine);
        let touching = |f: &Fighter| f.is_standing() && distance(f.position, mine.position) < reach;
        let touched = if tick >= mine.armed_at {
            arena.fighters.iter().position(touching)
        } else {
            None
        };
        match (touched, trap) {
            (Some(t), Some(trap)) => {
                arena.mines.remove(k);
                spring(arena, mine, t, trap);
            }
            (Some(_), None) => {
                arena.mines.remove(k);
                blast(arena, mine);
            }
            (None, _) => k += 1,
        }
    }
}

/// Trap `mine` catches fighter `t`: it bites with its spell's damage, never missed, on
/// a part drawn by `Arena::hits`, and, if the fighter still fights, holds it for its
/// `ticks` (`Effect::Trapped`): it stops, and neither acts nor runs for the door until
/// freed, in place of what held it before. The damage counts for the trap's layer, unless caught in its own.
fn spring(arena: &mut Arena, mine: Mine, t: usize, trap: TrapData) {
    let Some(o) = usize::try_from(mine.owner.0)
        .ok()
        .filter(|&o| o < arena.fighters.len())
    else {
        return;
    };
    let (owner, target) = (&arena.fighters[o], &arena.fighters[t]);
    let data = &owner.spells[mine.spell];
    let amount = spell_damage(
        &owner.stats,
        &target.stats_against(data, &arena.pierce),
        data,
    );
    let part = arena.hits.map(|w| roll_location(&mut arena.rng, &w));
    let (damage, down) = wound(arena, t, amount);
    let id = arena.fighters[t].id;
    arena.log.push(Event {
        tick: arena.tick,
        kind: EventKind::Blast {
            owner: mine.owner,
            spell: mine.spell,
            target: id,
            damage,
            part,
        },
    });
    strike(
        arena,
        (id, t),
        (damage, false, down),
        (DamageKind::Neutral, 0),
        None,
    );
    if t != o {
        let owner = &mut arena.fighters[o];
        owner.round_damage = owner.round_damage.saturating_add(damage);
    }
    let target = &mut arena.fighters[t];
    if !target.is_fighting() || trap.ticks == 0 {
        return;
    }
    let effect = Effect::Trapped {
        damage_percent: trap.damage_percent,
    };
    // Pulled onto it, it may already be held.
    target
        .effects
        .retain(|l| !matches!(l.effect, Effect::Trapped { .. }));
    target.effects.push(Lasting {
        effect,
        ticks_left: trap.ticks,
    });
    target.action = Action::Wait;
    arena.log.push(Event {
        tick: arena.tick,
        kind: EventKind::Afflicted {
            fighter: id,
            effect,
        },
    });
}

/// `damage`, raised by the share `target` takes more caught in a trap and the `bonus`
/// percentage the blow adds on such a target (`SpellData::held_damage_percent`), rounded
/// up.
fn on_trapped(target: &Fighter, damage: u32, bonus: u32) -> u32 {
    target.trapped().map_or(damage, |percent| {
        let raised =
            (u64::from(damage) * (100 + u64::from(percent) + u64::from(bonus))).div_ceil(100);
        u32::try_from(raised).unwrap_or(u32::MAX)
    })
}

/// Fighter `t`, just hit for `damage` HP, gets out of the trap holding it, if any and
/// the hit took HP.
fn free(arena: &mut Arena, t: usize, damage: u32) {
    let f = &mut arena.fighters[t];
    if damage == 0 || f.trapped().is_none() {
        return;
    }
    f.effects
        .retain(|l| !matches!(l.effect, Effect::Trapped { .. }));
    let fighter = f.id;
    arena.log.push(Event {
        tick: arena.tick,
        kind: EventKind::Freed { fighter },
    });
}

/// `mine` blasts: every fighter standing within `blast_radius`, its owner included,
/// takes its spell's damage, never missed, more if caught in a trap, which the blast
/// frees it from, on a part drawn by `Arena::hits`, then the hit's effects
/// (`strike`, `afflict`); the damage to others counts for its owner.
fn blast(arena: &mut Arena, mine: Mine) {
    let Some(o) = usize::try_from(mine.owner.0)
        .ok()
        .filter(|&o| o < arena.fighters.len())
    else {
        return;
    };
    let data = &arena.fighters[o].spells[mine.spell];
    let kind = data.damage_kind;
    let stunning = (kind, data.stun_percent);
    let (bleed_percent, accuracy_drop) = (data.bleed_percent, data.accuracy_drop);
    let lasting = (data.poison, data.hold);
    for t in 0..arena.fighters.len() {
        let target = &arena.fighters[t];
        if !target.is_standing()
            || distance(target.position, mine.position) > arena.mine_rules.blast_radius
        {
            continue;
        }
        let owner = &arena.fighters[o];
        let data = &owner.spells[mine.spell];
        let defender = target.stats_against(data, &arena.pierce);
        let amount = spell_damage(&owner.stats, &defender, data);
        let amount = on_trapped(target, amount, data.held_damage_percent);
        let part = arena.hits.map(|w| roll_location(&mut arena.rng, &w));
        let (damage, down) = wound(arena, t, amount);
        let id = arena.fighters[t].id;
        arena.log.push(Event {
            tick: arena.tick,
            kind: EventKind::Blast {
                owner: mine.owner,
                spell: mine.spell,
                target: id,
                damage,
                part,
            },
        });
        free(arena, t, damage);
        let cut = part.filter(|_| kind == DamageKind::Cutting);
        strike(arena, (id, t), (damage, false, down), stunning, cut);
        afflict(
            arena,
            (mine.owner, t),
            (bleed_percent, part),
            accuracy_drop,
            lasting,
        );
        if t != o {
            let owner = &mut arena.fighters[o];
            owner.round_damage = owner.round_damage.saturating_add(damage);
        }
    }
}

/// The spell, target and target index of fighter `i`'s cast, if it may land: the caster
/// free, the target standing, not allied, the spell ready, affordable and in reach, a
/// shot's line clear (`spell_blocked`), and for a spell that only sets up a blow
/// (`SpellData::sets_up`), of use: a pull on a target held and free to come closer, a net
/// on one nothing holds yet; likewise a rush, on a target too far to strike without it
/// (`of_use`).
fn ready_cast(arena: &Arena, i: usize) -> Option<(usize, FighterId, usize)> {
    let caster = &arena.fighters[i];
    let Action::Cast { spell, target } = caster.action else {
        return None;
    };
    let t = usize::try_from(target.0).ok()?;
    let defender = arena.fighters.get(t)?;
    let data = &caster.spells[spell];
    let ready = caster.is_free()
        && defender.is_standing()
        && caster.id != target
        && !arena.allied(caster.id, target)
        && can_cast_on(arena, caster, spell, defender)
        && data.gathers == 0
        && (!(data.sets_up() || data.rushes.is_some()) || of_use(arena, caster, spell, defender))
        && edge_distance(caster, defender) <= data.reach
        && !spell_blocked(arena, caster, data, defender);
    ready.then_some((spell, target, t))
}

/// Fighter `i` casts `spell` on the target, and on every other fighter standing within
/// its `area` of the target, but itself and its ally, in the arena's order (`hit`).
fn cast(arena: &mut Arena, i: usize, spell: usize, (target, t): (FighterId, usize)) {
    let caster = &mut arena.fighters[i];
    caster.spend(spell);
    caster.action = Action::Wait;
    let (me, radius) = (caster.id, caster.spells[spell].area);
    let center = arena.fighters[t].position;
    let around: Vec<(FighterId, usize)> = arena
        .fighters
        .iter()
        .enumerate()
        .filter(|&(k, f)| {
            radius > 0.0
                && k != t
                && f.id != me
                && f.is_standing()
                && !arena.allied(me, f.id)
                && distance(f.position, center) <= radius
        })
        .map(|(k, f)| (f.id, k))
        .collect();
    hit(arena, i, spell, (target, t));
    for target in around {
        hit(arena, i, spell, target);
    }
}

/// Fighter `i`'s `spell` reaches the target: one hit roll for all its blows
/// (`SpellData::blows`), then, for each blow while the target still stands (a blow
/// stunning it ends the cast), where it lands is drawn, the same damage dealt, more on a
/// target caught in a trap, which the first blow taking HP frees, logged, and its
/// effects on the target follow (`strike`, `afflict`).
fn hit(arena: &mut Arena, i: usize, spell: usize, (target, t): (FighterId, usize)) {
    let (caster, defender) = (&arena.fighters[i], &arena.fighters[t]);
    let data = &caster.spells[spell];
    let chance = spell_hit_percent(caster, &defender.stats, data, &arena.accuracy);
    let missed = chance < 100 && arena.rng.random_range(0..100) >= chance;
    let blows = if missed { 1 } else { data.blows.max(1) };
    let amount = if missed {
        0
    } else {
        spell_damage(
            &caster.stats,
            &defender.stats_against(data, &arena.pierce),
            data,
        )
    };
    let kind = data.damage_kind;
    let stunning = (kind, data.stun_percent);
    let sure_cut_hits = data.sure_cut_hits.filter(|_| !missed);
    let (bleed_percent, accuracy_drop) = (data.bleed_percent, data.accuracy_drop);
    let lasting = (data.poison, data.hold);
    let held_bonus = data.held_damage_percent;
    let caster = caster.id;
    for blow in 0..blows {
        if blow > 0 && !arena.fighters[t].is_standing() {
            break;
        }
        let part = match arena.hits {
            Some(weights) if !missed => Some(roll_location(&mut arena.rng, &weights)),
            _ => None,
        };
        let amount = on_trapped(&arena.fighters[t], amount, held_bonus);
        let (damage, down) = wound(arena, t, amount);
        let defender = &mut arena.fighters[t];
        let sure = sure_cut_hits.is_some_and(|hits| {
            defender.cleaving_hits += 1;
            defender.cleaving_hits >= hits
        });
        arena.log.push(Event {
            tick: arena.tick,
            kind: EventKind::Cast {
                caster,
                target,
                spell,
                damage,
                missed,
                part,
            },
        });
        free(arena, t, damage);
        let cut = part.filter(|_| kind == DamageKind::Cutting);
        strike(arena, (target, t), (damage, sure, down), stunning, cut);
        if !missed {
            afflict(
                arena,
                (caster, t),
                (bleed_percent, part),
                accuracy_drop,
                lasting,
            );
        }
        let caster = &mut arena.fighters[i];
        caster.round_damage = caster.round_damage.saturating_add(damage);
    }
}

/// What a hit from `source` leaves on the target, if it still fights: the part it
/// landed on bleeds with `bleed_percent`, drawn only if that part can and does not
/// already; its accuracy drops by `accuracy_drop`, adding up with the drops it has; a
/// `poison` takes the place of the one it has; a `hold` catches it as a trap does,
/// unless already caught (`Effect::Trapped`).
fn afflict(
    arena: &mut Arena,
    (source, t): (FighterId, usize),
    (bleed_percent, part): (u32, Option<Location>),
    accuracy_drop: Option<AccuracyDrop>,
    (poison, hold): (Option<PoisonData>, Option<TrapData>),
) {
    let defender = &arena.fighters[t];
    if !defender.is_fighting() {
        return;
    }
    let mut effects = Vec::new();
    if let Some(part) = part {
        let seconds = arena.bleed.seconds(part);
        if bleed_percent > 0
            && seconds > 0
            && !defender.bleeds(part)
            && arena.rng.random_range(0..100) < bleed_percent
        {
            let effect = Effect::Bleeding { part, source };
            effects.push((effect, seconds.saturating_mul(TICKS_PER_SECOND)));
        }
    }
    if let Some(drop) = accuracy_drop.filter(|d| d.percent > 0 && d.ticks > 0) {
        let effect = Effect::Blinded {
            percent: drop.percent,
        };
        effects.push((effect, drop.ticks));
    }
    if let Some(poison) = poison.filter(|p| p.hp_percent_per_second > 0 && p.seconds > 0) {
        let effect = Effect::Poisoned {
            source,
            hp_percent: poison.hp_percent_per_second,
        };
        effects.push((effect, poison.seconds.saturating_mul(TICKS_PER_SECOND)));
        arena.fighters[t]
            .effects
            .retain(|l| !matches!(l.effect, Effect::Poisoned { .. }));
    }
    let defender = &mut arena.fighters[t];
    if let Some(hold) = hold.filter(|h| h.ticks > 0 && defender.trapped().is_none()) {
        let effect = Effect::Trapped {
            damage_percent: hold.damage_percent,
        };
        effects.push((effect, hold.ticks));
        defender.action = Action::Wait;
    }
    let fighter = arena.fighters[t].id;
    for (effect, ticks_left) in effects {
        arena.fighters[t]
            .effects
            .push(Lasting { effect, ticks_left });
        arena.log.push(Event {
            tick: arena.tick,
            kind: EventKind::Afflicted { fighter, effect },
        });
    }
}
