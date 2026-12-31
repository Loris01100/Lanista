//! The camera of the fight shown big: it follows the fighters still standing, as close
//! as they all fit between the panels, their art enlarged by a whole factor once settled.

use macroquad::prelude::*;

use crate::fighter_sprite::PIXELS_PER_METRE;

/// Metres kept around the fighters followed: on the sides, above (the words rising over
/// them) and below.
const SIDE_ROOM: f32 = 1.5;
const TOP_ROOM: f32 = 2.5;
const BOTTOM_ROOM: f32 = 1.5;
/// The least height of floor shown, in metres: two fighters face to face are not
/// enlarged past it.
const CLOSEST: f32 = 11.0;
/// Metres to spare on each side before coming closer, so that fighters at the edge of a
/// framing do not make the camera go back and forth.
const TO_SPARE: f32 = 1.0;
/// How fast the camera catches up with what it follows, per second.
const FOLLOW: f32 = 3.0;
/// Gap to the scale aimed at, as a share of it, under which it is taken.
const SETTLED: f32 = 0.01;

/// The screen the fight is framed on, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub screen: Vec2,
    /// The part of it the panels leave free.
    pub free: Rect,
}

/// What the camera shows: the point of the world in the middle of the free part of the
/// screen, and the pixels a metre takes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Aim {
    centre: Vec2,
    scale: f32,
}

#[derive(Debug, Clone, Default)]
pub struct FightCamera {
    /// Where it is; none before the first frame.
    at: Option<Aim>,
    /// The scale it is going to: a whole factor, unless the screen is tiny.
    scale: f32,
}

impl FightCamera {
    /// Forgets where it is: the next `follow` goes straight to its fighters.
    pub fn cut(&mut self) {
        self.at = None;
    }

    /// Moves `dt` seconds closer to the framing of `standing` (none: it keeps its aim)
    /// in the `floor` of their arena, drawn in `world` with its walls.
    pub fn follow(&mut self, standing: Option<Rect>, floor: Vec2, world: Rect, on: Frame, dt: f32) {
        let Some(standing) = standing.or(self.at.is_none().then_some(world)) else {
            return;
        };
        let around = Rect::new(
            standing.x - SIDE_ROOM,
            standing.y - TOP_ROOM,
            standing.w + 2.0 * SIDE_ROOM,
            standing.h + TOP_ROOM + BOTTOM_ROOM,
        );
        let current = self.at.map(|_| self.scale);
        self.scale = scale(around, floor, world, on, current);
        let shown = on.free.size() / self.scale;
        let centre = vec2(
            keep_in(around.center().x, shown.x, world.x, world.right()),
            keep_in(around.center().y, shown.y, world.y, world.bottom()),
        );
        let share = 1.0 - (-FOLLOW * dt.max(0.0)).exp();
        self.at = Some(match self.at {
            None => Aim {
                centre,
                scale: self.scale,
            },
            Some(at) => {
                let scale = at.scale * (self.scale / at.scale).powf(share);
                let settled = (scale / self.scale - 1.0).abs() < SETTLED;
                Aim {
                    centre: at.centre.lerp(centre, share),
                    scale: if settled { self.scale } else { scale },
                }
            }
        });
    }

    /// The area of the world the whole screen shows; `world` whole before the first
    /// `follow`.
    #[must_use]
    pub fn view(&self, world: Rect, on: Frame) -> Rect {
        let at = self.at.unwrap_or_else(|| Aim {
            centre: world.center(),
            scale: fit(world.size(), on.free.size()),
        });
        // On a whole pixel of the screen: the floor does not shimmer as the camera moves.
        let corner = ((at.centre * at.scale) - on.free.center()).round() / at.scale;
        let size = on.screen / at.scale;
        Rect::new(corner.x, corner.y, size.x, size.y)
    }
}

/// Pixels a metre that show `size` metres in `room` pixels, as large as possible.
fn fit(size: Vec2, room: Vec2) -> f32 {
    (room.x / size.x).min(room.y / size.y)
}

/// The largest whole enlargement of the art that shows `around`, in pixels a metre,
/// coming closer than `current` only with room to spare. Never so far that the `floor`
/// takes less than the screen allows, nor closer than `CLOSEST`.
fn scale(around: Rect, floor: Vec2, world: Rect, on: Frame, current: Option<f32>) -> f32 {
    let free = on.free.size();
    let whole = |scale: f32| (scale / PIXELS_PER_METRE).floor() * PIXELS_PER_METRE;
    let farthest = whole(fit(floor, on.screen));
    if farthest < PIXELS_PER_METRE {
        return fit(world.size(), free);
    }
    let closest = whole(free.y / CLOSEST.min(world.h)).max(farthest);
    let fitting = |spare: f32| {
        let size = around.size() + Vec2::splat(2.0 * spare);
        whole(fit(size, free)).clamp(farthest, closest)
    };
    match current {
        Some(current) if fitting(0.0) > current => fitting(TO_SPARE).max(current),
        _ => fitting(0.0),
    }
}

/// `centre` moved so that the `shown` metres around it stay between `low` and `high`;
/// their middle if they are fewer.
fn keep_in(centre: f32, shown: f32, low: f32, high: f32) -> f32 {
    if shown >= high - low {
        return f32::midpoint(low, high);
    }
    centre.clamp(low + shown / 2.0, high - shown / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLOOR: Vec2 = vec2(20.0, 20.0);
    const WORLD: Rect = Rect::new(-1.0, -2.0, 22.0, 23.0);
    /// The Steam Deck's screen, a sheet down each side, the timer and the controls.
    const DECK: Frame = Frame {
        screen: vec2(1280.0, 800.0),
        free: Rect::new(280.0, 60.0, 720.0, 670.0),
    };

    /// Two fighters `apart` metres from each other, in the middle.
    fn duel(apart: f32) -> Rect {
        Rect::new(10.0 - apart / 2.0, 10.0, apart, 0.0)
    }

    fn after(camera: &mut FightCamera, standing: Option<Rect>, seconds: f32) -> Rect {
        let mut left = seconds;
        while left > 0.0 {
            camera.follow(standing, FLOOR, WORLD, DECK, 1.0 / 60.0);
            left -= 1.0 / 60.0;
        }
        camera.view(WORLD, DECK)
    }

    /// How many screen pixels a pixel of the art takes.
    fn factor(view: Rect) -> f32 {
        DECK.screen.x / view.w / PIXELS_PER_METRE
    }

    #[test]
    fn a_duel_is_shown_twice_as_large_then_three_times_once_close() {
        let mut camera = FightCamera::default();
        let start = after(&mut camera, Some(duel(14.0)), 0.01);
        assert!((factor(start) - 2.0).abs() < 1e-4, "{start:?}");
        let close = after(&mut camera, Some(duel(2.0)), 3.0);
        assert!((factor(close) - 3.0).abs() < 1e-4, "{close:?}");
        // Knocked out: nobody left to follow, the camera stays.
        assert_eq!(after(&mut camera, None, 3.0), close);
        // Wherever they are, a 20 m floor never gets smaller than ×2.
        let corners = Some(Rect::new(0.0, 0.0, 20.0, 20.0));
        let far = after(&mut camera, corners, 5.0);
        assert!((factor(far) - 2.0).abs() < 1e-4, "{far:?}");
    }

    #[test]
    fn a_fighter_at_the_edge_of_the_framing_does_not_make_it_waver() {
        let mut camera = FightCamera::default();
        // 12 m fit at ×3: 9 m between the fighters at most, 7 to come closer.
        after(&mut camera, Some(duel(9.5)), 1.0);
        assert!((factor(after(&mut camera, Some(duel(8.5)), 3.0)) - 2.0).abs() < 1e-4);
        assert!((factor(after(&mut camera, Some(duel(6.5)), 3.0)) - 3.0).abs() < 1e-4);
        assert!((factor(after(&mut camera, Some(duel(8.5)), 3.0)) - 3.0).abs() < 1e-4);
    }

    #[test]
    fn the_fighters_are_shown_between_the_panels() {
        for (x, y) in [(0.5, 0.5), (19.5, 0.5), (0.5, 19.5), (19.5, 19.5)] {
            let mut camera = FightCamera::default();
            let view = after(&mut camera, Some(Rect::new(x, y, 0.0, 0.0)), 1.0);
            let at = (vec2(x, y) - view.point()) * (DECK.screen.x / view.w);
            assert!(DECK.free.contains(at), "{x} {y}: {at}");
        }
    }

    #[test]
    fn a_screen_too_small_for_the_floor_shrinks_the_art() {
        let tiny = Frame {
            screen: vec2(320.0, 200.0),
            free: Rect::new(80.0, 20.0, 160.0, 160.0),
        };
        let mut camera = FightCamera::default();
        camera.follow(Some(duel(2.0)), FLOOR, WORLD, tiny, 0.1);
        let view = camera.view(WORLD, tiny);
        assert!((tiny.screen.x / view.w - 160.0 / 23.0).abs() < 1e-3);
    }
}
