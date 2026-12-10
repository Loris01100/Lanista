//! Fighters walking, fleeing through a door, kept apart and inside the walls.

use super::formulas::path_direction;
use super::rules::Pillar;
use super::spells::distance;
use super::{Arena, DT, METERS_PER_SPEED, RADIUS, Vec2};
use crate::ai::Action;
use crate::log::{Event, EventKind};

/// Every fighter on the run and free walks for the nearest door, every tick, around the
/// pillars, the mines it sees and the other fighters: one standing in the way blocks it.
// ponytail: goes round the nearest one in the way, no plan to lure a blocker off the door.
pub(super) fn run_for_the_door(arena: &mut Arena) {
    let doors = arena.doors();
    for i in 0..arena.fighters.len() {
        let f = &arena.fighters[i];
        if !f.fleeing || !f.is_free() {
            continue;
        }
        let others = arena
            .fighters
            .iter()
            .filter(|o| o.id != f.id && o.is_fighting())
            .map(|o| Pillar {
                x: o.position.x,
                y: o.position.y,
                radius: RADIUS,
            });
        let obstacles: Vec<Pillar> = arena.obstacles(f.id).into_iter().chain(others).collect();
        let Some(&door) = doors
            .iter()
            .min_by(|a, b| distance(f.position, **a).total_cmp(&distance(f.position, **b)))
        else {
            return;
        };
        let direction = path_direction(&obstacles, f.position, door);
        arena.fighters[i].action = Action::Move(direction);
    }
}

/// Every fighter on the run that reached a door, or still running when time is up,
/// gives up: out of the fight, alive.
pub(super) fn escape(arena: &mut Arena) {
    let doors = arena.doors();
    let last = arena.tick + 1 >= arena.max_ticks;
    for f in &mut arena.fighters {
        let out = doors
            .iter()
            .any(|&d| distance(f.position, d) <= 2.0 * RADIUS);
        if f.fleeing && f.is_fighting() && (last || out) {
            f.surrendered = true;
            f.action = Action::Wait;
            arena.log.push(Event {
                tick: arena.tick,
                kind: EventKind::Surrender { fighter: f.id },
            });
        }
    }
}

/// Moves every fighter free that chose to, at its speed slowed by the ground, and
/// sped up by fear for one running for the door.
pub(super) fn move_fighters(arena: &mut Arena) {
    let ground = f64::from(arena.speed_percent) / 100.0;
    let fear = f64::from(arena.flee_speed_percent) / 100.0;
    for f in arena.fighters.iter_mut().filter(|f| f.is_free()) {
        if let Action::Move(direction) = f.action {
            let length = direction.length();
            if length > 0.0 {
                let ground = if f.fleeing { ground * fear } else { ground };
                let step = f64::from(f.stats.speed) * METERS_PER_SPEED * ground * DT / length;
                f.position.x += direction.x * step;
                f.position.y += direction.y * step;
            }
        }
    }
}

/// Pushes overlapping fighters still fighting apart, each by half the overlap; a fighter
/// down stays where it lies and the one standing takes the whole push.
// ponytail: one pass in index order, a crowded melee may keep small overlaps; iterate if visible.
pub(super) fn separate(arena: &mut Arena) {
    let fighters = &mut arena.fighters;
    for i in 0..fighters.len() {
        for j in i + 1..fighters.len() {
            let (a, b) = (&fighters[i], &fighters[j]);
            if !a.is_fighting() || !b.is_fighting() || !a.is_standing() && !b.is_standing() {
                continue;
            }
            let offset = Vec2::new(b.position.x - a.position.x, b.position.y - a.position.y);
            let distance = offset.length();
            let overlap = 2.0 * RADIUS - distance;
            if overlap <= 0.0 {
                continue;
            }
            // Same center: no direction to push along, pick one.
            let normal = if distance > 0.0 {
                Vec2::new(offset.x / distance, offset.y / distance)
            } else {
                Vec2::new(1.0, 0.0)
            };
            // A fighter down does not move: the one standing takes the whole push.
            let (push_a, push_b) = match (a.is_standing(), b.is_standing()) {
                (true, false) => (overlap, 0.0),
                (false, true) => (0.0, overlap),
                _ => (overlap / 2.0, overlap / 2.0),
            };
            fighters[i].position.x -= normal.x * push_a;
            fighters[i].position.y -= normal.y * push_a;
            fighters[j].position.x += normal.x * push_b;
            fighters[j].position.y += normal.y * push_b;
        }
    }
}

/// Pushes every fighter still in the fight out of the pillars, then back inside the
/// walls; the others lie where they fell.
pub(super) fn keep_inside(arena: &mut Arena) {
    let (low, high) = arena.reachable();
    for f in arena.fighters.iter_mut().filter(|f| f.is_fighting()) {
        for p in &arena.pillars {
            let offset = Vec2::new(f.position.x - p.x, f.position.y - p.y);
            let distance = offset.length();
            let clearance = p.radius + RADIUS;
            if distance >= clearance {
                continue;
            }
            // On the center: no direction to push along, pick one.
            let normal = if distance > 0.0 {
                Vec2::new(offset.x / distance, offset.y / distance)
            } else {
                Vec2::new(1.0, 0.0)
            };
            f.position.x = p.x + normal.x * clearance;
            f.position.y = p.y + normal.y * clearance;
        }
        f.position.x = f.position.x.clamp(low.x, high.x);
        f.position.y = f.position.y.clamp(low.y, high.y);
    }
}
