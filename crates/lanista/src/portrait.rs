//! The fighters shown in the interface, out of a fight: `show` keeps a place for one in
//! an egui layout and asks for it, then `Portraits::draw` draws all those asked for this
//! frame into one texture, before egui paints it on screen.

use lanista_core::design_data::DesignData;
use lanista_core::fighter::ClassId;
use lanista_core::fighter::appearance::Appearance;
use lanista_core::fighter::career::CareerFighter;
use lanista_core::fighter::equipment::OffHand;
use macroquad::prelude::{Color, Rect, vec2};
use reesch::egui::emath::GuiRounding;
use reesch::{Assets, SceneTarget, egui};

use crate::fighter_sprite::{
    Dress, IDLE_SECONDS, Missing, PIXELS_PER_METRE, Placement, SHEET, SPRITE_SIZE, draw_fighter,
};
use crate::theme;

/// Pixels on a side of a fighter's image.
const PIXELS: f32 = SHEET.frame_width;
/// Pixels a list has room for: the head and the shoulders.
const BUST: f32 = 20.0;
/// Pixels left out above a bust.
const BUST_TOP: f32 = 1.0;
/// Images on a side of the texture: more fighters than a screen ever lists.
const ACROSS: u16 = 16;

/// What of a fighter is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// All of it, moving as it does at rest in a fight.
    Whole,
    /// Its head and shoulders, still: a list where every row moves is hard to read.
    Bust,
}

/// A fighter asked for: how it looks, and the image of it.
#[derive(Clone)]
struct Asked {
    look: Appearance,
    class: ClassId,
    loadout: usize,
    missing: Missing,
    frame: u16,
}

/// What `show` finds in egui's memory: the texture, none without a window (the tests),
/// and the fighters asked for since the frame began.
#[derive(Clone, Default)]
struct Page {
    texture: Option<egui::TextureId>,
    asked: Vec<Asked>,
}

/// The texture the portraits are drawn into, and those of this frame.
#[derive(Default)]
pub struct Portraits {
    target: Option<SceneTarget>,
    asked: Vec<Asked>,
}

impl Portraits {
    /// Lets `show` be used from here on, until `collect`.
    pub fn open(&mut self, ui: &egui::Context) {
        let side = u32::from(ACROSS * 32);
        let target = self
            .target
            .get_or_insert_with(|| SceneTarget::new(side, side));
        let page = Page {
            texture: Some(target.egui_id()),
            asked: Vec::new(),
        };
        ui.data_mut(|data| data.insert_temp(egui::Id::NULL, page));
    }

    /// Takes the fighters `show` asked for, for `draw`.
    pub fn collect(&mut self, ui: &egui::Context) {
        let page = ui.data_mut(|data| data.remove_temp::<Page>(egui::Id::NULL));
        self.asked = page.unwrap_or_default().asked;
    }

    /// Draws them into the texture, one pixel each of theirs. To call before egui paints.
    pub fn draw(&self, assets: &Assets, data: &DesignData) {
        let Some(target) = self.target.as_ref().filter(|_| !self.asked.is_empty()) else {
            return;
        };
        let side = f32::from(ACROSS) * SPRITE_SIZE;
        let clear = Color::new(0.0, 0.0, 0.0, 0.0);
        target.draw(Rect::new(0.0, 0.0, side, side), clear, || {
            for (n, asked) in (0..).zip(&self.asked) {
                let corner = corner(n) / PIXELS_PER_METRE;
                let at = vec2(corner.x, corner.y) + SPRITE_SIZE / 2.0;
                let class = data.class(asked.class);
                let loadout = class.and_then(|c| c.loadout(asked.loadout));
                let dress = Dress {
                    look: &asked.look,
                    class: class.map_or("", |c| c.key.as_str()),
                    off_hand: loadout.map_or(OffHand::Free, |l| l.off_hand),
                    loadout: loadout.map_or("", |l| l.key.as_str()),
                };
                let placement = Placement {
                    x: at.x,
                    y: at.y,
                    frame: asked.frame,
                    special: false,
                    flip_x: false,
                    shade: 1.0,
                    missing: asked.missing,
                };
                draw_fighter(assets, &data.fighter.appearance, &dress, &placement);
            }
        });
    }
}

/// Top left corner of the `n`-th image of the texture, in its pixels.
fn corner(n: u16) -> egui::Vec2 {
    egui::vec2(f32::from(n % ACROSS), f32::from(n / ACROSS)) * PIXELS
}

/// How many of the screen's pixels each of a fighter's takes in a picture of `side`
/// pixels, always whole so that they stay sharp and even, and the part of its image
/// that the picture shows then.
fn framing(shot: Shot, side: f32) -> (f32, egui::Rect) {
    let factor = |pixels: f32| (side / pixels + 0.01).floor().max(1.0);
    match shot {
        Shot::Whole => {
            let all = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(PIXELS));
            (factor(PIXELS), all)
        }
        // What a whole factor leaves of the place shows more of the body.
        Shot::Bust => {
            let factor = factor(BUST);
            let shown = (side / factor).min(PIXELS - BUST_TOP);
            let at = egui::pos2((PIXELS - shown) / 2.0, BUST_TOP);
            let part = egui::Rect::from_min_size(at, egui::Vec2::splat(shown));
            (factor, part)
        }
    }
}

/// Where the texture holds `part` of its `n`-th image: upside down, as every target's.
fn uv(n: u16, part: egui::Rect) -> egui::Rect {
    let all = f32::from(ACROSS) * PIXELS;
    let part = part.translate(corner(n));
    let at = |p: egui::Pos2| egui::pos2(p.x / all, 1.0 - p.y / all);
    egui::Rect::from_min_max(at(part.min), at(part.max))
}

/// `fighter` in a square of `side` points, carrying what it does in its `loadout`,
/// without the limbs it lost.
pub fn show(
    ui: &mut egui::Ui,
    fighter: &CareerFighter,
    loadout: usize,
    (shot, side): (Shot, f32),
) -> egui::Response {
    let (place, response) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
    // A list asks only for the fighters on screen, however many it holds.
    if !ui.is_rect_visible(place) {
        return response;
    }
    let frame = match shot {
        Shot::Whole => idle_frame(ui.input(|i| i.time), fighter.id),
        Shot::Bust => 0,
    };
    let asked = Asked {
        look: fighter.appearance.clone(),
        class: fighter.class,
        loadout,
        missing: Missing::from_injuries(&fighter.injuries),
        frame,
    };
    let Some((texture, n)) = ui.data_mut(|data| {
        let page = data.get_temp_mut_or_default::<Page>(egui::Id::NULL);
        let n = u16::try_from(page.asked.len()).ok()?;
        let texture = page.texture.filter(|_| n < ACROSS * ACROSS)?;
        page.asked.push(asked);
        Some((texture, n))
    }) else {
        return response;
    };
    let scale = ui.ctx().pixels_per_point();
    let place = place.round_to_pixels(scale);
    // Lighter than the screens: dark hair and leather would be lost on them.
    let painter = ui.painter();
    painter.rect_filled(place, 4.0, theme::WOOD_LIGHTER);
    let (factor, part) = framing(shot, place.width() * scale);
    // Standing on the bottom of its place.
    let drawn = part.size() * factor / scale;
    let corner = egui::pos2(place.center().x - drawn.x / 2.0, place.bottom() - drawn.y);
    let rect = egui::Rect::from_min_size(corner.round_to_pixels(scale), drawn);
    painter.image(texture, rect, uv(n, part), egui::Color32::WHITE);
    response
}

/// The image at rest at `time`, in seconds; fighters side by side do not breathe
/// together.
fn idle_frame(time: f64, id: u64) -> u16 {
    let columns = u64::from(SHEET.columns);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "images since the game started"
    )]
    let step = (time / f64::from(IDLE_SECONDS)) as u64;
    u16::try_from((step + id % columns) % columns).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_enlarged_by_a_whole_factor() {
        let whole = |side| framing(Shot::Whole, side).0;
        // 1280 × 800, then 1080p, where the same place has 1.35 times the pixels.
        assert_eq!([whole(160.0), whole(216.0)], [5.0, 6.0]);
        assert_eq!([whole(96.0), whole(129.6)], [3.0, 4.0]);
        // Too small a place: once, never less.
        assert_eq!(whole(20.0), 1.0);
    }

    #[test]
    fn a_bust_fills_its_place_and_stays_within_its_image() {
        for side in [30.0, 40.0, 54.0, 80.0] {
            let (factor, part) = framing(Shot::Bust, side);
            assert_eq!(factor.fract(), 0.0);
            assert!((part.width() * factor - side).abs() < 1e-3, "{side}");
            assert!(part.min.x >= 0.0 && part.max.x <= PIXELS && part.max.y <= PIXELS);
        }
    }

    #[test]
    fn each_image_has_its_own_part_of_the_texture_upside_down() {
        let all = framing(Shot::Whole, 32.0).1;
        let first = uv(0, all);
        assert_eq!(first.min, egui::pos2(0.0, 1.0));
        assert_eq!(first.max, egui::pos2(1.0 / 16.0, 1.0 - 1.0 / 16.0));
        // The seventeenth starts the second row.
        assert_eq!(uv(16, all).min, egui::pos2(0.0, 1.0 - 1.0 / 16.0));
    }

    #[test]
    fn a_fighter_at_rest_goes_through_its_four_images() {
        let seen: Vec<u16> = (0..5).map(|k| idle_frame(f64::from(k) * 0.25, 4)).collect();
        assert_eq!(seen, [0, 1, 2, 3, 0]);
        assert_eq!(idle_frame(0.0, 7), 3);
    }
}
