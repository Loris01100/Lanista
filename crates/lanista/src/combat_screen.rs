//! Watching the club's fights of the week, one shown big and the others in clickable thumbnails drawn into render targets. Speed and « Passer
//! au résultat » are shared; each fight goes at its own pace and stops on its own.

use std::path::PathBuf;
use std::rc::Rc;

use lanista_core::combat::TICKS_PER_DECISION;
use lanista_core::design_data::DesignData;
use lanista_core::log::EventKind;
use macroquad::prelude::*;
use reesch::{
    Assets, Audio, Bindings, SceneTarget, Screen, Transition, egui, fit_camera, pixel_view,
};

use crate::Action;
use crate::arena_scene::STANDS;
use crate::entrance::{self, Entrance};
use crate::fatal_blow::FatalBlow;
use crate::fight_camera::{FightCamera, Frame};
use crate::fight_view::{Cast, FightView};
use crate::fighter_sprite::PIXELS_PER_METRE;
use crate::lang::tr;
use crate::options;
use crate::theme;

pub use crate::fight_view::{DEATH_SOUND, HIT_SOUND};

mod panels;
pub(crate) use panels::{cost_text, tenths};
use panels::{presented, result_view};

// ponytail: placeholder music.
pub const MUSIC: &str = "placeholder/music.wav";
/// Fight speeds offered, a factor of real time.
const SPEEDS: [f32; 3] = [0.5, 1.0, 1.5];
/// Their labels, in the same order.
const SPEED_LABELS: [&str; 3] = ["speed-slow", "speed-normal", "speed-fast"];
/// The slow motion on a death, a severed limb or a knock-out in the fight shown big:
/// how much it slows the fights, for how many real seconds.
const SLOW_MOTION: f32 = 0.25;
const SLOW_MOTION_SECONDS: f32 = 1.0;
/// Pixels of a thumbnail's render target, 16:10; a thumbnail is as wide as a sheet.
const THUMBNAIL_PIXELS: (u32, u32) = (384, 240);
/// Gap around the windows and thumbnails, in points.
const MARGIN: f32 = 12.0;
/// Width of a fighter's sheet down each side, in points.
const SHEET_WIDTH: f32 = 240.0;
/// Points the camera keeps its fighters off, at the top for the timer and at the bottom
/// for the controls: the floor goes on under both.
const TOP_ROOM: f32 = 60.0;
const BOTTOM_ROOM: f32 = 70.0;
/// The largest interface size the fight's windows take: past it, the sheets
/// and the feed leave no room for the arena.
const MAX_UI_SCALE: f32 = 1.0;
const THUMBNAIL_FRAME: Color = Color::new(0.9, 0.85, 0.7, 1.0);
/// Over a thumbnail whose fight is over.
const FINISHED: Color = Color::new(0.55, 0.55, 0.55, 1.0);
/// Width of the pause menu.
const PAUSE_WIDTH: f32 = 220.0;
/// Height of the presentation's rows before they scroll, a melee of twenty.
const PRESENTATION_HEIGHT: f32 = 420.0;
/// The presentation's headings: a column each in the table, a line each on a card.
const INTRO_HEADINGS: [&str; 7] = [
    "presentation-fighter",
    "presentation-class",
    "presentation-loadout",
    "presentation-elo",
    "presentation-season",
    "presentation-career",
    "presentation-armour",
];
/// Lines of the fight's feed.
const FEED_LINES: usize = 4;
/// Size of the words over the fighters, in points.
const POPUP_SIZE: f32 = 22.0;
/// Size of « Victoire ! » or « Défaite » over the arena, in points.
const RESULT_SIZE: f32 = 36.0;
/// Damage taken by the club's fighters, a lighter blood to read on the sand.
const CLUB_HURT: egui::Color32 = egui::Color32::from_rgb(0xF0, 0x5A, 0x48);

/// A fight to watch: before its first tick, with who is who.
#[derive(Debug, Clone, PartialEq)]
pub struct Watched {
    pub arena: lanista_core::combat::Arena,
    pub cast: Cast,
}

pub struct CombatScreen {
    data: Rc<DesignData>,
    views: Vec<FightView>,
    /// The fight shown big.
    focus: usize,
    /// One per thumbnail, made at the first update: tests never draw.
    targets: Vec<SceneTarget>,
    /// The name under the pointer, shown at the next frame.
    hovered: Option<String>,
    bindings: Bindings<Action>,
    /// Fight speed, a factor of real time: one of `SPEEDS`.
    speed: f32,
    /// Folder where the options chosen are kept; `None` keeps nothing.
    settings: Option<PathBuf>,
    /// Whether the pause menu, opened by Échap, is laid over the screen; the fights
    /// wait meanwhile.
    paused: bool,
    /// Real seconds of slow motion left.
    slow_motion: f32,
    /// Events of the fight shown big already looked at for a slow motion.
    seen_events: usize,
    /// Whether the options, opened from the pause menu, are laid over it.
    options_open: bool,
    /// Whether the table presenting the fighters of the fight shown big is open, from
    /// the controls' « Présentation »; the fights wait meanwhile.
    presenting: bool,
    /// Their entrance, if on, instead of the table; the fights wait meanwhile.
    entrance: Option<Entrance>,
    /// The fatal blow of the first fight, a duel, if on, until shown.
    fatal_blow: Option<FatalBlow>,
    /// Screen pixels per UI point at the last update: the room the windows take.
    pixels_per_point: f32,
    /// The camera of the fight shown big.
    camera: FightCamera,
}

impl CombatScreen {
    /// Watches `fights` from their first tick, the first one big. Once all are over,
    /// « Continuer » goes back.
    pub fn watch(data: Rc<DesignData>, fights: Vec<Watched>, bindings: Bindings<Action>) -> Self {
        let views: Vec<FightView> = fights
            .into_iter()
            .map(|f| FightView::new(f.arena, f.cast))
            .collect();
        let display = options::display();
        let entrance = views
            .first()
            .filter(|_| display.entrance)
            .map(|v| Entrance::new(presented(v)));
        let fatal_blow = views
            .first()
            .filter(|_| display.fatal_blow)
            .and_then(|v| FatalBlow::find(&v.arena));
        Self {
            data,
            views,
            focus: 0,
            targets: Vec::new(),
            hovered: None,
            bindings,
            speed: 1.0,
            settings: None,
            paused: false,
            slow_motion: 0.0,
            seen_events: 0,
            options_open: false,
            presenting: false,
            entrance,
            fatal_blow,
            pixels_per_point: 1.0,
            camera: FightCamera::default(),
        }
    }

    /// Keeps the options chosen on this screen in `folder`.
    #[must_use]
    pub fn keeping_settings_in(mut self, folder: Option<PathBuf>) -> Self {
        self.settings = folder;
        self
    }

    /// The fight shown big.
    fn fight(&self) -> &FightView {
        &self.views[self.focus]
    }

    /// The fights on screen, the one shown big among them.
    #[cfg(test)]
    pub(crate) fn views(&self) -> &[FightView] {
        &self.views
    }

    /// Whether any fight is still going.
    pub(crate) fn running(&self) -> bool {
        self.views.iter().any(FightView::running)
    }

    /// Plays the rest of every fight at once, without drawing them.
    fn skip(&mut self) {
        self.hold(false);
        self.end_entrance();
        self.fatal_blow = None;
        for view in &mut self.views {
            view.skip();
        }
    }

    /// Plays `dt` seconds of fight time in every fight; returns the sounds of the one
    /// shown big. No macroquad call, so tests can drive it.
    pub(crate) fn advance(&mut self, dt: f32) -> Vec<&'static str> {
        let mut heard = Vec::new();
        for (k, view) in self.views.iter_mut().enumerate() {
            let sounds = view.advance(dt);
            if k == self.focus {
                heard = sounds;
            }
        }
        heard
    }

    /// Holds every fight where it is, or lets them all go on.
    fn hold(&mut self, held: bool) {
        for view in &mut self.views {
            view.hold_at = held.then_some(view.arena.tick);
        }
    }

    /// Whether the fights are held, from « Pause » or « Décision suivante ».
    fn held(&self) -> bool {
        self.views.iter().any(|v| v.hold_at.is_some())
    }

    /// Plays every fight to its next decision, then holds it.
    fn step(&mut self) {
        for view in &mut self.views {
            let next = (view.arena.tick / TICKS_PER_DECISION + 1) * TICKS_PER_DECISION;
            view.hold_at = Some(next);
        }
    }

    /// Whether the fight shown big has had a death, a severed limb or a knock-out since
    /// the last look.
    fn dramatic(&mut self) -> bool {
        let log = &self.views[self.focus].arena.log;
        let new = log.get(self.seen_events..).unwrap_or_default();
        self.seen_events = log.len();
        new.iter().any(|e| {
            matches!(
                e.kind,
                EventKind::Death { .. } | EventKind::Sever { .. } | EventKind::KnockedOut { .. }
            )
        })
    }

    /// The fights shown as thumbnails, in order: all but the one shown big.
    fn thumbnailed(&self) -> Vec<usize> {
        (0..self.views.len()).filter(|&k| k != self.focus).collect()
    }

    /// Plays `dt` seconds of the entrance, if on, and ends it once over.
    pub(crate) fn enter(&mut self, dt: f32) {
        let Some(entrance) = &mut self.entrance else {
            return;
        };
        entrance.advance(dt);
        let (walked, over) = (entrance.walked(), entrance.is_over());
        self.views[self.focus].walk_in(walked, dt);
        if over {
            self.end_entrance();
        }
    }

    /// Ends the entrance, if on: the fighters in place, the fights free to start.
    fn end_entrance(&mut self) {
        if self.entrance.take().is_some() {
            self.views[self.focus].walk_in(1.0, 0.0);
        }
    }

    /// Plays `dt` real seconds: the entrance, the fatal blow, or the fights at their
    /// speed; returns the sounds of the one shown big.
    pub(crate) fn play(&mut self, dt: f32) -> Vec<&'static str> {
        if self.entrance.is_some() {
            self.enter(dt);
            return Vec::new();
        }
        if self.presenting {
            return Vec::new();
        }
        if let Some(blow) = &mut self.fatal_blow {
            let live = &mut self.views[0];
            if blow.missed(live) {
                self.fatal_blow = None;
            } else if self.focus == 0 && blow.begins(live) {
                // The other fights wait meanwhile.
                let sounds = blow.play(live, dt);
                // The blow is its own slow motion.
                self.seen_events = live.arena.log.len();
                if blow.is_over() {
                    self.fatal_blow = None;
                }
                return sounds;
            }
        }
        let slowed = if self.slow_motion > 0.0 {
            SLOW_MOTION
        } else {
            1.0
        };
        self.slow_motion = (self.slow_motion - dt).max(0.0);
        let sounds = self.advance(dt * self.speed * slowed);
        if self.dramatic() {
            self.slow_motion = SLOW_MOTION_SECONDS;
        }
        sounds
    }

    /// Whether the fatal blow is being shown.
    fn striking(&self) -> bool {
        self.fatal_blow.as_ref().is_some_and(FatalBlow::playing)
    }

    /// Whether a cutscene takes the screen: the entrance or the fatal blow.
    fn cutscene(&self) -> bool {
        self.entrance.is_some() || self.striking()
    }

    /// The fight drawn big: the one shown big, or the replay of its fatal blow.
    fn shown(&self) -> &FightView {
        self.fatal_blow
            .as_ref()
            .and_then(FatalBlow::replay)
            .unwrap_or_else(|| self.fight())
    }

    /// The camera of the fight shown big: following its fighters (`FightCamera`), going
    /// from one fighter to the next during the entrance, closing in on the fatal blow.
    fn main_camera(&self) -> Camera2D {
        let screen = vec2(screen_width(), screen_height());
        let shown = |view| pixel_view(view, screen, PIXELS_PER_METRE);
        let fight = self.fight();
        let main = self.camera.view(fight.framed(), self.frame(screen));
        if let Some(entrance) = &self.entrance {
            let close_up = |id| {
                fight
                    .place(id)
                    .map_or(main, |at| shown(entrance::close_up(at)))
            };
            return fit_camera(entrance.view(main, close_up));
        }
        let Some(blow) = self.fatal_blow.as_ref().filter(|_| self.striking()) else {
            return fit_camera(main);
        };
        let mut camera = fit_camera(blow.view(main, shown));
        if blow.mirrored() {
            camera.zoom.x = -camera.zoom.x;
        }
        camera
    }

    /// Moves the camera `dt` seconds after the fighters standing, the whole floor during
    /// the entrance; it waits during the fatal blow, which has its own shots.
    fn follow(&mut self, dt: f32) {
        if self.striking() {
            return;
        }
        let on = self.frame(vec2(screen_width(), screen_height()));
        let fight = &self.views[self.focus];
        let floor = fight.floor();
        let standing = if self.entrance.is_some() {
            self.camera.cut();
            Some(floor)
        } else {
            fight.standing()
        };
        self.camera
            .follow(standing, floor.size(), fight.framed(), on, dt);
    }

    /// A `screen` of that many pixels, and what the panels leave free of it: a sheet on
    /// each side, the timer above, the controls below.
    fn frame(&self, screen: Vec2) -> Frame {
        let points = self.pixels_per_point;
        let side = (SHEET_WIDTH + 2.0 * (MARGIN + theme::FRAME_BORDER)) * points;
        let (top, bottom) = (TOP_ROOM * points, BOTTOM_ROOM * points);
        let free = vec2(screen.x - 2.0 * side, screen.y - top - bottom).max(Vec2::ONE);
        Frame {
            screen,
            free: Rect::new((screen.x - free.x) / 2.0, top, free.x, free.y),
        }
    }

    /// Speed buttons and « Passer au résultat » while the fights go on. Returns whether
    /// to go back, from the result's « Continuer ».
    fn controls(&mut self, ui: &egui::Context) -> bool {
        if self.cutscene() && !self.running() {
            return false; // the last blow replayed: no control left to show
        }
        egui::Window::new(tr!("controls"))
            .title_bar(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -MARGIN])
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                theme::Frame::Wood.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if !self.cutscene() {
                            ui.toggle_value(&mut self.presenting, tr!("presentation-open"));
                        }
                        if self.running() {
                            for (speed, key) in SPEEDS.into_iter().zip(SPEED_LABELS) {
                                ui.selectable_value(&mut self.speed, speed, tr!(key));
                            }
                            let mut held = self.held();
                            if ui.toggle_value(&mut held, tr!("hold")).changed() {
                                self.hold(held);
                            }
                            if ui.button(tr!("step-decision")).clicked() {
                                self.step();
                            }
                            if ui.button(tr!("skip-to-result")).clicked() {
                                self.skip();
                            }
                        }
                    })
                });
            });
        self.result(ui)
    }

    /// Over the arena once the fight shown big is over, its result; « Continuer » once
    /// every fight is over. Returns whether it was clicked.
    fn result(&self, ui: &egui::Context) -> bool {
        if self.fight().running() || self.striking() {
            return false;
        }
        let mut done = false;
        egui::Window::new("result")
            .title_bar(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                theme::Frame::Wood.show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        result_view(ui, self.fight());
                        if !self.running() {
                            ui.add_space(6.0);
                            done = ui.button(tr!("continue")).clicked();
                        }
                    });
                });
            });
        done
    }

    /// The pause menu in the middle of the screen while `paused` and the options are
    /// closed: « Reprendre », « Options », « Quitter le combat »; returns whether to
    /// leave the fights.
    fn pause_menu(&mut self, ui: &egui::Context) -> bool {
        if !self.paused || self.options_open {
            return false;
        }
        let mut leave = false;
        let modal = egui::Modal::new(egui::Id::new("pause")).show(ui, |ui| {
            ui.set_width(PAUSE_WIDTH);
            ui.vertical_centered_justified(|ui| {
                ui.heading(tr!("pause"));
                ui.add_space(6.0);
                if ui.button(tr!("resume")).clicked() {
                    self.paused = false;
                }
                if ui.button(tr!("options")).clicked() {
                    self.options_open = true;
                }
                leave = ui.button(tr!("leave-fight")).clicked();
            });
        });
        // Not `should_close`: the Échap that opened the menu would close it at once.
        if modal.backdrop_response.clicked() {
            self.paused = false;
        }
        leave
    }

    /// A click on a thumbnail shows its fight big; the name of the fighter under the
    /// pointer in the big view is shown next to it.
    fn point(&mut self, ui: &egui::Context) {
        self.hovered = None;
        if ui.is_pointer_over_area() {
            return;
        }
        let mouse = Vec2::from(mouse_position());
        let rects = thumbnail_rects(self.views.len() - 1, self.pixels_per_point, screen_height());
        if let Some(slot) = rects.iter().position(|r| r.contains(mouse)) {
            if !self.cutscene() && is_mouse_button_pressed(MouseButton::Left) {
                self.focus = self.thumbnailed()[slot];
                self.seen_events = self.fight().arena.log.len();
                self.camera.cut();
            }
            return;
        }
        let world = self.main_camera().screen_to_world(mouse);
        self.hovered = self
            .fight()
            .fighter_at(world)
            .map(|id| self.fight().name(id));
    }
}

/// Where the `count` thumbnails go on a screen `height` pixels high, in screen pixels at
/// `points` pixels a UI point: stacked in the bottom left corner, each as wide as a
/// sheet, 16:10.
#[must_use]
fn thumbnail_rects(count: usize, points: f32, height: f32) -> Vec<Rect> {
    let (w, margin) = (SHEET_WIDTH * points, MARGIN * points);
    let h = w * 10.0 / 16.0;
    (0..count)
        .map(|i| {
            #[expect(clippy::cast_precision_loss, reason = "three thumbnails at most")]
            let above = (count - i) as f32;
            Rect::new(margin, height - above * (h + margin), w, h)
        })
        .collect()
}

impl Screen for CombatScreen {
    fn update(&mut self, ui: &egui::Context, assets: &Assets, audio: &mut Audio) -> Transition {
        self.pixels_per_point = ui.pixels_per_point();
        // Échap opens or closes the pause menu; the options take it while open.
        if !self.options_open && self.bindings.pressed(ui, &Action::Quit) {
            self.paused = !self.paused;
        }
        let keys = !self.paused;
        for (k, speed) in SPEEDS.into_iter().enumerate() {
            if keys && self.bindings.pressed(ui, &Action::Speed(k)) {
                self.speed = speed;
            }
        }
        if keys && self.running() && self.bindings.pressed(ui, &Action::Hold) {
            self.hold(!self.held());
        }
        if keys && self.running() && self.bindings.pressed(ui, &Action::Step) {
            self.step();
        }
        if keys && self.bindings.pressed(ui, &Action::Skip) {
            if self.entrance.is_some() {
                self.end_entrance();
            } else if self.striking() {
                self.fatal_blow = None;
            } else if self.presenting {
                self.presenting = false;
            } else if self.running() {
                self.skip();
            }
        }
        if self.controls(ui) || self.pause_menu(ui) {
            return Transition::Pop;
        }
        while self.targets.len() + 1 < self.views.len() {
            let (w, h) = THUMBNAIL_PIXELS;
            self.targets.push(SceneTarget::new(w, h));
        }
        self.follow(get_frame_time());
        self.point(ui);
        if let Some(name) = &self.hovered
            && let Some(at) = ui.pointer_hover_pos()
        {
            egui::Area::new(egui::Id::new("fighter_name"))
                .fixed_pos(at + egui::vec2(14.0, 14.0))
                .interactable(false)
                .show(ui, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| ui.label(name));
                });
        }
        if !self.cutscene() {
            self.timer(ui);
            let feed = self.feed(ui);
            self.sheets(ui, feed);
        }
        if self.entrance.is_none() {
            self.popups(ui);
        }
        if self
            .fatal_blow
            .as_ref()
            .is_some_and(|b| b.replay().is_some())
        {
            egui::Area::new(egui::Id::new("replay"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, 3.0 * MARGIN])
                .interactable(false)
                .show(ui, |ui| ui.heading(tr!("replay")));
        }
        self.card(ui);
        self.presentation(ui);
        // ponytail: no screen to tell a failure on; the options then last until the
        // game closes.
        let _ = options::window(ui, audio, self.settings.as_deref(), &mut self.options_open);
        audio.play_music(assets, MUSIC);
        if self.paused {
            return Transition::None;
        }
        for sound in self.play(get_frame_time()) {
            audio.play_effect(assets, sound);
        }
        Transition::None
    }

    fn max_ui_scale(&self) -> Option<f32> {
        Some(MAX_UI_SCALE)
    }

    fn draw(&self, assets: &Assets) {
        // The thumbnails first: drawing into a target changes the camera.
        let shown = self.thumbnailed();
        for (target, &k) in self.targets.iter().zip(&shown) {
            let view = &self.views[k];
            target.draw(view.framed(), STANDS, || view.draw(assets, &self.data));
        }
        clear_background(STANDS);
        set_camera(&self.main_camera());
        self.shown().draw(assets, &self.data);
        set_default_camera();
        let rects = thumbnail_rects(shown.len(), self.pixels_per_point, screen_height());
        for ((target, &k), rect) in self.targets.iter().zip(&shown).zip(rects) {
            let over = !self.views[k].running();
            target.show(rect, if over { FINISHED } else { WHITE });
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, THUMBNAIL_FRAME);
        }
    }
}

#[cfg(test)]
mod tests;
