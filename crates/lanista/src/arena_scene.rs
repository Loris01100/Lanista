//! What surrounds a fight: the floor, the walls and their doors, the stands and their crowd,
//! the pillars. Its colours follow the colosseum's continent, its make the colosseum's
//! prestige, and a title is fought at night, by torchlight. Drawn from the sheets of
//! `art/scripts/draw_arenas.lua`, in world coordinates, a camera on it.

use lanista_core::colosseum::{ColosseumData, Continent};
use lanista_core::combat::{Arena, Pillar};
use macroquad::prelude::*;
use reesch::Assets;

use crate::fight_view::to_f32;
use crate::fighter_sprite::{PIXELS_PER_METRE, SPRITE_SIZE};

/// Beyond the last row of seats.
pub const STANDS: Color = Color::new(0.02, 0.015, 0.015, 1.0);
/// The shadow under a fighter, in its frame.
const SHADOW: &str = "arenas/shadow.png";
/// A torch, its images side by side.
const TORCH: &str = "arenas/torch.png";
/// A torch's light.
const GLOW: &str = "arenas/glow.png";

/// Prestige from which a colosseum is built in stone, in wood below.
const STONE_PRESTIGE: u32 = 2;

/// Side of the repeated drawings, in pixels.
const TILE: f32 = 160.0;
// The places on a sheet, in pixels.
const SAND: Rect = Rect::new(0.0, 0.0, TILE, TILE);
const DEEP_SAND: Rect = Rect::new(0.0, 160.0, TILE, TILE);
const NORTH_WALL: Rect = Rect::new(0.0, 320.0, TILE, 36.0);
const SOUTH_EDGE: Rect = Rect::new(0.0, 356.0, TILE, EDGE);
const SIDE_EDGE: Rect = Rect::new(120.0, 486.0, EDGE, TILE);
/// The first of the `VARIANTS` rows of seats above, below, left and right of the floor.
const SEATS: [Rect; 4] = [
    Rect::new(0.0, 366.0, TILE, ROW),
    Rect::new(0.0, 426.0, TILE, ROW),
    Rect::new(0.0, 486.0, ROW, TILE),
    Rect::new(60.0, 486.0, ROW, TILE),
];
const VARIANTS: u16 = 4;
/// The stairs of the seats above and below, then of those on the sides.
const STAIRS: Rect = Rect::new(130.0, 486.0, ROW, ROW);
const SIDE_STAIRS: Rect = Rect::new(145.0, 486.0, ROW, ROW);
const PILLAR: Rect = Rect::new(0.0, 646.0, 56.0, 66.0);
/// The middle of the pillar on its drawing, which is of this radius.
const PILLAR_MIDDLE: Vec2 = Vec2::new(24.0, 38.0);
const PILLAR_RADIUS: f32 = 24.0;
const NORTH_DOOR: Rect = Rect::new(56.0, 646.0, 40.0, 36.0);
const SOUTH_DOOR: Rect = Rect::new(56.0, 682.0, 40.0, 12.0);
const BANNER: Rect = Rect::new(96.0, 646.0, 14.0, 23.0);
const TORCH_SIZE: Vec2 = Vec2::new(12.0, 24.0);
const TORCH_FRAMES: f64 = 4.0;
const TORCH_FRAME_SECONDS: f64 = 0.12;
const GLOW_SIZE: Vec2 = Vec2::new(200.0, 200.0);

/// Width of the walls seen from above, and depth of a row of seats.
const EDGE: f32 = 10.0;
const ROW: f32 = 15.0;
/// Rows of seats drawn, darker and darker down to `STANDS`: past the edge of a wide
/// screen around a duel.
const ROWS: u16 = 48;
/// Between two stairs along a side.
const STAIRS_APART: f32 = 160.0;
/// From the middle of the wall to each banner, and to each torch, on both sides.
const BANNERS: [f32; 3] = [60.0, 120.0, 180.0];
const TORCHES: [f32; 3] = [32.0, 90.0, 150.0];
/// The walls' shadow on the floor.
const WALL_SHADOW: Color = Color::new(0.1, 0.05, 0.02, 0.28);

/// Colour of the day, then of the night, over the floor, the walls and the stands: the
/// fighters keep their own, so they stand out at night.
const DAY: [Color; 3] = [WHITE, WHITE, WHITE];
const NIGHT: [Color; 3] = [
    Color::new(0.6, 0.5, 0.56, 1.0),
    Color::new(0.62, 0.56, 0.7, 1.0),
    Color::new(0.46, 0.42, 0.62, 1.0),
];

/// Where and when a fight takes place, as far as its decor goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting {
    pub continent: Continent,
    /// Built in stone, a great colosseum; in wood, a small one.
    pub stone: bool,
    /// Fought at night, by torchlight: the fights that matter most.
    pub night: bool,
}

impl Default for Setting {
    fn default() -> Self {
        Self {
            continent: Continent::Europe,
            stone: false,
            night: false,
        }
    }
}

impl Setting {
    /// The setting of a fight in `colosseum`, for its title or not.
    #[must_use]
    pub fn new(colosseum: &ColosseumData, title: bool) -> Self {
        Self {
            continent: colosseum.continent,
            stone: colosseum.prestige >= STONE_PRESTIGE,
            night: title,
        }
    }

    /// Its sheet, in the assets.
    fn sheet(self) -> String {
        let continent = match self.continent {
            Continent::Europe => "europe",
            Continent::Asia => "asia",
            Continent::Americas => "americas",
            Continent::Africa => "africa",
            Continent::Oceania => "oceania",
        };
        let make = if self.stone { "stone" } else { "wood" };
        format!("arenas/{continent}_{make}.png")
    }
}

/// Every drawing of the arenas, to load.
#[must_use]
pub fn texture_paths() -> Vec<String> {
    let sheets = Continent::ALL.into_iter().flat_map(|continent| {
        [false, true].map(|stone| {
            Setting {
                continent,
                stone,
                night: false,
            }
            .sheet()
        })
    });
    sheets
        .chain([SHADOW, TORCH, GLOW].map(str::to_owned))
        .collect()
}

/// The pieces that cover `area` with copies of `tile` side by side, the first one
/// starting `shift` into it: the part of the sheet and where it goes, all in pixels.
fn tiles(area: Rect, tile: Rect, shift: Vec2) -> Vec<(Rect, Vec2)> {
    let mut pieces = Vec::new();
    let mut y = area.y;
    while y < area.bottom() {
        let from_y = (y - area.y + shift.y) % tile.h;
        let h = (tile.h - from_y).min(area.bottom() - y);
        let mut x = area.x;
        while x < area.right() {
            let from_x = (x - area.x + shift.x) % tile.w;
            let w = (tile.w - from_x).min(area.right() - x);
            let source = Rect::new(tile.x + from_x, tile.y + from_y, w, h);
            pieces.push((source, vec2(x, y)));
            x += w;
        }
        y += h;
    }
    pieces
}

/// `source` a hair smaller, so that rounding never picks a pixel of its neighbours on the
/// sheet.
fn inside(source: Rect) -> Rect {
    const HAIR: f32 = 0.02;
    Rect::new(
        source.x + HAIR,
        source.y + HAIR,
        source.w - 2.0 * HAIR,
        source.h - 2.0 * HAIR,
    )
}

/// Draws the part `source` of `texture` with its corner at `at`, in pixels of the art,
/// a hair over the next one: rounding would leave a line between two while the camera zooms.
fn piece(texture: &Texture2D, source: Rect, at: Vec2, color: Color) {
    draw_texture_ex(
        texture,
        at.x / PIXELS_PER_METRE,
        at.y / PIXELS_PER_METRE,
        color,
        DrawTextureParams {
            dest_size: Some(source.size() / PIXELS_PER_METRE + Vec2::splat(0.001)),
            source: Some(inside(source)),
            ..Default::default()
        },
    );
}

fn fill(texture: &Texture2D, area: Rect, tile: Rect, shift: Vec2, color: Color) {
    for (source, at) in tiles(area, tile, shift) {
        piece(texture, source, at, color);
    }
}

fn shaded(color: Color, by: f32) -> Color {
    Color::new(color.r * by, color.g * by, color.b * by, color.a)
}

/// Draws everything around the fighters of `arena` but its pillars (`draw_pillar`): the
/// stands, the floor (deep sand where it slows), the walls, their doors and banners, and
/// the torches at night.
pub fn draw_arena(assets: &Assets, setting: Setting, arena: &Arena) {
    let Some(sheet) = assets.try_texture(&setting.sheet()) else {
        return;
    };
    // Whole pixels, a melee's floor being of any size.
    let floor = Rect::new(
        0.0,
        0.0,
        (to_f32(arena.width) * PIXELS_PER_METRE).round(),
        (to_f32(arena.height) * PIXELS_PER_METRE).round(),
    );
    let [ground, walls, stands] = if setting.night { NIGHT } else { DAY };
    let outside = Rect::new(
        -EDGE,
        -NORTH_WALL.h,
        floor.w + 2.0 * EDGE,
        floor.h + NORTH_WALL.h + EDGE,
    );
    draw_stands(sheet, outside, stands);

    let sand = if arena.speed_percent < 100 {
        DEEP_SAND
    } else {
        SAND
    };
    fill(sheet, floor, sand, Vec2::ZERO, ground);
    let meters = floor.size() / PIXELS_PER_METRE;
    draw_rectangle(0.0, 0.0, meters.x, 0.35, WALL_SHADOW);
    draw_rectangle(0.0, 0.35, 0.2, meters.y - 0.35, WALL_SHADOW);

    let north = Rect::new(outside.x, outside.y, outside.w, NORTH_WALL.h);
    fill(sheet, north, NORTH_WALL, Vec2::ZERO, walls);
    for x in [outside.x, floor.w] {
        let side = Rect::new(x, outside.y, EDGE, outside.h);
        fill(sheet, side, SIDE_EDGE, Vec2::ZERO, walls);
    }
    let south = Rect::new(outside.x, floor.h, outside.w, EDGE);
    fill(sheet, south, SOUTH_EDGE, Vec2::ZERO, walls);
    let torches = if setting.night {
        torches(floor)
    } else {
        Vec::new()
    };
    // Before the doors and the banners, which it would wash out.
    draw_light(assets, &torches);
    // ponytail: doors in the walls above and below only, as every arena's are.
    for door in arena.doors() {
        let left = (to_f32(door.x) * PIXELS_PER_METRE).round() - NORTH_DOOR.w / 2.0;
        if door.y * 2.0 < arena.height {
            piece(sheet, NORTH_DOOR, vec2(left, outside.y), walls);
        } else {
            piece(sheet, SOUTH_DOOR, vec2(left, floor.h - 1.0), walls);
        }
    }
    // A small colosseum decks itself out for a title only.
    if setting.stone || setting.night {
        for x in along(floor.w, &BANNERS, BANNER.w) {
            piece(sheet, BANNER, vec2(x, 7.0 - NORTH_WALL.h), walls);
        }
    }
    draw_torches(assets, &torches);
}

/// The left of each thing `width` wide `offsets` away from the middle of a wall `length`
/// long, on both sides, those that fit.
fn along(length: f32, offsets: &[f32], width: f32) -> Vec<f32> {
    offsets
        .iter()
        .filter(|&&offset| offset + width / 2.0 < length / 2.0)
        .flat_map(|&offset| [-offset, offset])
        .map(|offset| (length / 2.0 + offset - width / 2.0).round())
        .collect()
}

/// The rows of seats around `outside`, a stair at each corner and along each side, the
/// further the darker.
fn draw_stands(sheet: &Texture2D, outside: Rect, color: Color) {
    let middle = outside.center();
    for row in 0..ROWS {
        let color = shaded(color, (1.0 - f32::from(row) / f32::from(ROWS)).powi(2));
        let inner = f32::from(row) * ROW;
        let (left, top) = (outside.x - inner, outside.y - inner);
        let (right, bottom) = (outside.right() + inner, outside.bottom() + inner);
        let (across, down) = (right - left, bottom - top);
        let areas = [
            Rect::new(left, top - ROW, across, ROW),
            Rect::new(left, bottom, across, ROW),
            Rect::new(left - ROW, top, ROW, down),
            Rect::new(right, top, ROW, down),
        ];
        // Another drawing each row, shifted by whole seats: no repeat to see.
        let variant = f32::from(row * 3 % VARIANTS);
        let shifts = [
            vec2(f32::from(row * 56 % 160), 0.0),
            vec2(f32::from((row * 56 + 80) % 160), 0.0),
            vec2(0.0, f32::from(row * 50 % 160)),
            vec2(0.0, f32::from((row * 50 + 80) % 160)),
        ];
        for (k, (area, shift)) in areas.into_iter().zip(shifts).enumerate() {
            let sideways = k >= 2;
            let mut seats = SEATS[k];
            if sideways {
                seats.x += variant * ROW;
            } else {
                seats.y += variant * ROW;
            }
            fill(sheet, area, seats, shift, color);
            let (length, stairs) = if sideways {
                (down, SIDE_STAIRS)
            } else {
                (across, STAIRS)
            };
            let mut offset = STAIRS_APART / 2.0;
            while offset + ROW < length / 2.0 {
                for offset in [-offset, offset] {
                    let at = if sideways {
                        vec2(area.x, (middle.y + offset - ROW / 2.0).round())
                    } else {
                        vec2((middle.x + offset - ROW / 2.0).round(), area.y)
                    };
                    piece(sheet, stairs, at, color);
                }
                offset += STAIRS_APART;
            }
        }
        for x in [left - ROW, right] {
            for y in [top - ROW, bottom] {
                piece(sheet, STAIRS, vec2(x, y), color);
            }
        }
    }
}

/// The corner of each torch on the four walls, in pixels.
fn torches(floor: Rect) -> Vec<Vec2> {
    let mut places = Vec::new();
    for x in along(floor.w, &TORCHES, TORCH_SIZE.x) {
        places.push(vec2(x, 2.0 - NORTH_WALL.h));
        places.push(vec2(x, floor.h - TORCH_SIZE.y / 2.0));
    }
    for share in [0.25, 0.5, 0.75] {
        let y = (floor.h * share).round() - TORCH_SIZE.y / 2.0;
        places.push(vec2(-EDGE - 1.0, y));
        places.push(vec2(floor.w - 1.0, y));
    }
    places
}

/// The light of `torches`, which leaves the middle of a large floor dark.
fn draw_light(assets: &Assets, torches: &[Vec2]) {
    let Some(glow) = assets.try_texture(GLOW) else {
        return;
    };
    let flame = vec2(TORCH_SIZE.x / 2.0, 8.0);
    let light = Rect::new(0.0, 0.0, GLOW_SIZE.x, GLOW_SIZE.y);
    for &at in torches {
        piece(glow, light, at + flame - GLOW_SIZE / 2.0, WHITE);
    }
}

fn draw_torches(assets: &Assets, torches: &[Vec2]) {
    let Some(torch) = assets.try_texture(TORCH) else {
        return;
    };
    let mut beat = get_time() / TORCH_FRAME_SECONDS;
    for &at in torches {
        let frame = to_f32(beat.rem_euclid(TORCH_FRAMES).floor());
        let source = Rect::new(frame * TORCH_SIZE.x, 0.0, TORCH_SIZE.x, TORCH_SIZE.y);
        piece(torch, source, at, WHITE);
        // They do not flicker together.
        beat += 1.7;
    }
}

/// Draws a pillar, taller than the fighters' feet: before those in front of it, after
/// those behind.
pub fn draw_pillar(assets: &Assets, setting: Setting, pillar: &Pillar) {
    let Some(sheet) = assets.try_texture(&setting.sheet()) else {
        return;
    };
    let scale = to_f32(pillar.radius) / PILLAR_RADIUS;
    let [_, walls, _] = if setting.night { NIGHT } else { DAY };
    draw_texture_ex(
        sheet,
        to_f32(pillar.x) - PILLAR_MIDDLE.x * scale,
        to_f32(pillar.y) - PILLAR_MIDDLE.y * scale,
        walls,
        DrawTextureParams {
            dest_size: Some(PILLAR.size() * scale),
            source: Some(inside(PILLAR)),
            ..Default::default()
        },
    );
}

/// Draws the shadow of a fighter on its feet at `at`, in meters.
pub fn draw_shadow(assets: &Assets, at: Vec2) {
    if let Some(shadow) = assets.try_texture(SHADOW) {
        let size = Vec2::splat(SPRITE_SIZE * PIXELS_PER_METRE);
        let corner = at * PIXELS_PER_METRE - size / 2.0;
        piece(shadow, Rect::new(0.0, 0.0, size.x, size.y), corner, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lanista_core::design_data::DesignData;

    #[test]
    fn every_drawing_of_the_arenas_is_in_the_assets() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let paths = texture_paths();
        assert_eq!(paths.len(), 13);
        for path in paths {
            assert!(root.join(&path).is_file(), "missing {path}");
        }
    }

    #[test]
    fn a_fight_is_set_by_its_continent_its_prestige_and_its_title() {
        let data = DesignData::load().unwrap();
        let found = |key: &str, title| {
            let colosseums = &data.world.colosseums;
            Setting::new(colosseums.iter().find(|c| c.key == key).unwrap(), title)
        };
        assert_eq!(found("arles", false).sheet(), "arenas/europe_wood.png");
        assert_eq!(found("merida", false).sheet(), "arenas/europe_stone.png");
        assert_eq!(found("karakorum", false).sheet(), "arenas/asia_stone.png");
        assert!(!found("rome", false).night);
        // The same place for its title, at night.
        assert!(found("rome", true).night && found("arles", true).night);
        assert_eq!(found("rome", true).sheet(), found("rome", false).sheet());
        // Every continent has a small colosseum and a great one.
        for continent in Continent::ALL {
            for stone in [false, true] {
                assert!(
                    data.world
                        .colosseums
                        .iter()
                        .map(|c| Setting::new(c, false))
                        .any(|s| s.continent == continent && s.stone == stone),
                    "{continent:?}, stone: {stone}"
                );
            }
        }
    }

    #[test]
    fn tiles_cover_their_area_and_nothing_else() {
        // A melee's floor, and a row of seats starting inside its drawing.
        for (area, tile, shift) in [
            (Rect::new(0.0, 0.0, 490.0, 490.0), DEEP_SAND, Vec2::ZERO),
            (
                Rect::new(-25.0, -51.0, 450.0, ROW),
                SEATS[0],
                vec2(56.0, 0.0),
            ),
        ] {
            let pieces = tiles(area, tile, shift);
            let covered: f32 = pieces.iter().map(|(source, _)| source.w * source.h).sum();
            assert!((covered - area.w * area.h).abs() < 1e-2);
            for (source, at) in pieces {
                assert!(source.x >= tile.x && source.right() <= tile.right());
                assert!(source.y >= tile.y && source.bottom() <= tile.bottom());
                assert!(at.x >= area.x && at.x + source.w <= area.right());
                assert!(at.y >= area.y && at.y + source.h <= area.bottom());
            }
        }
    }

    #[test]
    fn a_narrow_wall_has_fewer_banners() {
        assert_eq!(along(400.0, &BANNERS, BANNER.w).len(), 6);
        assert_eq!(along(160.0, &BANNERS, BANNER.w), [13.0, 133.0]);
    }
}
