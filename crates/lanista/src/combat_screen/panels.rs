//! The panels drawn over a watched fight: the fighters' presentation, the duelists'
//! card, the timer, the feed, the damage popups and the fighter sheets with
//! their spells, anatomy and states.

use lanista_core::combat::TICKS_PER_SECOND;
use lanista_core::design_data::Cost;
use lanista_core::fighter::injury::{Location, Side};
use lanista_core::fighter::{Effect, Fighter, FighterId};
use lanista_core::log::{Event, EventKind};
use macroquad::prelude::*;
use reesch::egui;

use crate::club_screen::gauge;
use crate::entrance::Entrance;
use crate::fight_view::{Cast, FightView, Tone, Verdict};
use crate::lang::tr;
use crate::texts::{part_injury_text, part_name, record_text};
use crate::theme;

use super::{
    CLUB_HURT, CombatScreen, FEED_LINES, INTRO_HEADINGS, MARGIN, POPUP_SIZE, PRESENTATION_HEIGHT,
    RESULT_SIZE, SHEET_WIDTH, thumbnail_rects,
};

impl CombatScreen {
    /// While `presenting`, the fighters of the fight shown big in the middle of the
    /// screen, one row each, the club's in bronze: class, loadout, Elo in the fight's
    /// colosseum, season and career records, armour refused. Its cross closes it.
    pub(super) fn presentation(&mut self, ui: &egui::Context) {
        let cast = &self.views[self.focus].cast;
        egui::Window::new(tr!("presentation"))
            .open(&mut self.presenting)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(PRESENTATION_HEIGHT)
                    .show(ui, |ui| {
                        egui::Grid::new("presentation_grid")
                            .striped(true)
                            .spacing([16.0, 6.0])
                            .show(ui, |ui| {
                                for key in INTRO_HEADINGS {
                                    ui.strong(tr!(key));
                                }
                                ui.end_row();
                                for k in 0..cast.intros.len() {
                                    for text in intro_texts(cast, k).into_iter().flatten() {
                                        ui.label(text);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });
    }

    /// During the entrance, the card of the fighter the camera has stopped on, on the
    /// right: what the presentation tells, without the stats a recruiter would pay to learn.
    pub(super) fn card(&self, ui: &egui::Context) {
        let Some([name, told @ ..]) = self
            .entrance
            .as_ref()
            .and_then(Entrance::card)
            .and_then(|id| usize::try_from(id.0).ok())
            .and_then(|k| intro_texts(&self.fight().cast, k))
        else {
            return;
        };
        egui::Window::new("entrance-card")
            .title_bar(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_CENTER, [-3.0 * MARGIN, 0.0])
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                theme::Frame::Wood.show(ui, |ui| {
                    ui.heading(name);
                    egui::Grid::new("entrance-grid")
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            for (key, text) in INTRO_HEADINGS[1..].iter().zip(told) {
                                ui.strong(tr!(key));
                                ui.label(text);
                                ui.end_row();
                            }
                        });
                });
            });
    }

    /// Top middle, the time left before the time limit of the fight shown big, the next
    /// elimination of a melee under it.
    pub(super) fn timer(&self, ui: &egui::Context) {
        let fight = self.fight();
        let arena = &fight.arena;
        egui::Window::new(tr!("timer"))
            .title_bar(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, [0.0, MARGIN])
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                theme::Frame::Wood.show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.heading(clock(arena.max_ticks.saturating_sub(arena.tick)));
                        for line in fight.elimination_lines() {
                            ui.label(line);
                        }
                    });
                });
            });
    }

    /// The last moments of the fight shown big, in the bottom right corner: who hit whom,
    /// for how much and where, the wounds and falls. Returns the points it takes at the
    /// bottom of the screen.
    pub(super) fn feed(&self, ui: &egui::Context) -> f32 {
        let lines = self.fight().feed(FEED_LINES);
        if lines.is_empty() {
            return 0.0;
        }
        egui::Window::new(tr!("feed"))
            .title_bar(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-MARGIN, -MARGIN])
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                theme::Frame::Wood.show(ui, |ui| {
                    ui.set_width(SHEET_WIDTH);
                    let weak = ui.visuals().weak_text_color();
                    let last = lines.len() - 1;
                    for (k, line) in lines.iter().enumerate() {
                        let text = egui::RichText::new(line).small();
                        ui.label(if k == last { text } else { text.color(weak) });
                    }
                });
            })
            .map_or(0.0, |shown| shown.response.rect.height() + MARGIN)
    }

    /// Over the fighters of the fight shown big, the words of their last hits and
    /// wounds, rising and fading: the damage taken, red for the club's fighters, a miss
    /// in grey, a wound in blood, a fall in bronze.
    pub(super) fn popups(&self, ui: &egui::Context) {
        let fight = self.shown();
        let camera = self.main_camera();
        let points = ui.pixels_per_point();
        let painter = ui.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("popups"),
        ));
        let font = egui::FontId::proportional(POPUP_SIZE);
        let line = ui.fonts(|fonts| fonts.row_height(&font));
        for (at, popup) in fight.shown_popups() {
            let screen = camera.world_to_screen(at) / points;
            let pos = egui::pos2(screen.x, screen.y - popup.lift() * line);
            let color = match popup.tone {
                Tone::Damage if fight.cast.club.contains(&popup.fighter) => CLUB_HURT,
                Tone::Damage => theme::PARCHMENT,
                Tone::Miss => egui::Color32::from_gray(0xB0),
                Tone::Wound => CLUB_HURT,
                Tone::Out => theme::BRONZE,
            };
            let fade = popup.fade();
            let shadow = egui::Color32::BLACK.gamma_multiply(fade);
            for offset in [egui::vec2(1.5, 1.5), egui::vec2(-1.0, 1.5)] {
                painter.text(
                    pos + offset,
                    egui::Align2::CENTER_BOTTOM,
                    &popup.text,
                    font.clone(),
                    shadow,
                );
            }
            painter.text(
                pos,
                egui::Align2::CENTER_BOTTOM,
                &popup.text,
                font.clone(),
                color.gamma_multiply(fade),
            );
        }
    }

    /// Down each side, the left one above the thumbnails, the right one above the feed
    /// and the `feed` points it takes, the sheets of the fight shown big: each fighter's
    /// bars, its spells, where it was hit and what still lasts on it. A duel's fighters
    /// one each side, the club's on the left; a melee's club fighters on the left.
    pub(super) fn sheets(&self, ui: &egui::Context, feed: f32) {
        let fight = self.fight();
        let thumbnails = thumbnail_rects(self.views.len() - 1, 1.0, 0.0)
            .first()
            .map_or(0.0, |r| -r.y);
        let left = egui::Align2::LEFT_TOP;
        if let Some([club, other]) = duelists(fight) {
            sheet_window(ui, "sheet-left", left, thumbnails, |ui| {
                sheet(ui, fight, club);
            });
            let right = egui::Align2::RIGHT_TOP;
            sheet_window(ui, "sheet-right", right, feed, |ui| {
                sheet(ui, fight, other);
            });
            return;
        }
        let club: Vec<_> = fight
            .arena
            .fighters
            .iter()
            .filter(|f| fight.cast.club.contains(&f.id))
            .collect();
        if club.is_empty() {
            return;
        }
        sheet_window(ui, "sheet-left", left, thumbnails, |ui| {
            for f in club {
                sheet(ui, fight, f);
                ui.add_space(6.0);
            }
        });
    }
}

/// A duel's two fighters, the club's first; none for a melee.
fn duelists(fight: &FightView) -> Option<[&Fighter; 2]> {
    let [a, b] = fight.arena.fighters.as_slice() else {
        return None;
    };
    let club = &fight.cast.club;
    Some(if club.contains(&b.id) && !club.contains(&a.id) {
        [b, a]
    } else {
        [a, b]
    })
}

/// `f`'s hit points, mana, endurance and elements, a bar and a colour each, those its
/// class has not left out.
fn bars(ui: &mut egui::Ui, f: &Fighter) {
    gauge(ui, &tr!("stat-hp"), f.hp, f.stats.hp, theme::HP_BAR);
    for (name, g, color) in [
        (tr!("mana"), &f.mana, theme::MANA_BAR),
        (tr!("endurance"), &f.endurance, theme::ENDURANCE_BAR),
        (tr!("elements"), &f.elements, theme::ELEMENTS_BAR),
    ] {
        if g.max > 0 {
            gauge(ui, &name, g.current, g.max, color);
        }
    }
}

/// A sheet's window, `SHEET_WIDTH` wide in the `anchor` top corner, what goes past the
/// `below` points kept free at the screen's bottom scrolling.
fn sheet_window(
    ui: &egui::Context,
    id: &str,
    anchor: egui::Align2,
    below: f32,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let x = if anchor == egui::Align2::RIGHT_TOP {
        -MARGIN
    } else {
        MARGIN
    };
    egui::Window::new(id)
        .title_bar(false)
        .resizable(false)
        .anchor(anchor, [x, MARGIN])
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            theme::Frame::Wood.show(ui, |ui| {
                ui.set_width(SHEET_WIDTH);
                let height = ui.ctx().screen_rect().height() - below - 4.0 * MARGIN;
                egui::ScrollArea::vertical()
                    .max_height(height)
                    // As tall as it needs: a window would stop at egui's default height.
                    .min_scrolled_height(height)
                    .show(ui, contents);
            });
        });
}

/// `f`'s sheet: its name and Elo, on as many lines as they take, its bars, its spells,
/// where it was hit and what lasts on it.
fn sheet(ui: &mut egui::Ui, fight: &FightView, f: &Fighter) {
    ui.strong(fight.name_and_elo(f.id));
    bars(ui, f);
    ui.scope(|ui| {
        // Lines of text, not of buttons.
        ui.spacing_mut().interact_size.y = 0.0;
        spells(ui, f);
    });
    ui.separator();
    // Its style is its own: what follows still wraps.
    ui.scope(|ui| anatomy(ui, &fight.arena.log, f));
    for (line, wound, hint) in states(f) {
        let color = if wound {
            ui.visuals().error_fg_color
        } else {
            ui.visuals().warn_fg_color
        };
        ui.label(egui::RichText::new(line).small().color(color))
            .on_hover_text(hint);
    }
}

/// The result of `fight`: for the club, « Victoire ! » in green or « Défaite » in red,
/// big, then who won and how the others went out, a sentence each.
/// Those the entrance presents in turn: both fighters of a duel, the club's in a melee.
pub(super) fn presented(view: &FightView) -> Vec<FighterId> {
    let duel = view.arena.fighters.len() == 2;
    view.arena
        .fighters
        .iter()
        .map(|f| f.id)
        .filter(|id| duel || view.cast.club.contains(id))
        .filter(|id| usize::try_from(id.0).is_ok_and(|k| k < view.cast.intros.len()))
        .collect()
}

/// What the presentation tells of fighter `k` of `cast`, under `INTRO_HEADINGS`, the
/// club's name in bronze; none for a fighter it does not know.
fn intro_texts(cast: &Cast, k: usize) -> Option<[egui::RichText; 7]> {
    let intro = cast.intros.get(k)?;
    let mut name = egui::RichText::new(&intro.name).strong();
    if cast.club.contains(&FighterId(u32::try_from(k).ok()?)) {
        name = name.color(theme::BRONZE);
    }
    let elo = cast
        .elos
        .get(k)
        .copied()
        .flatten()
        .map_or_else(|| tr!("presentation-unranked"), |elo| elo.to_string());
    let armour = if intro.no_armour {
        egui::RichText::new(tr!("plan-no-armour")).color(theme::BLOOD)
    } else {
        egui::RichText::new(tr!("presentation-armoured"))
    };
    Some([
        name,
        intro.class.as_str().into(),
        intro.loadout.as_str().into(),
        elo.into(),
        record_text(intro.season).into(),
        record_text(intro.career).into(),
        armour,
    ])
}

pub(super) fn result_view(ui: &mut egui::Ui, fight: &FightView) {
    // One line per sentence.
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    if let Some(verdict) = fight.verdict() {
        let (text, color) = match verdict {
            Verdict::Victory => (tr!("verdict-victory"), theme::LAUREL),
            Verdict::Defeat => (tr!("verdict-defeat"), theme::BLOOD),
            Verdict::NoWinner => (tr!("verdict-no-winner"), theme::BRONZE),
        };
        ui.label(
            egui::RichText::new(text)
                .size(RESULT_SIZE)
                .strong()
                .color(color),
        );
    }
    for line in fight.result() {
        ui.label(line);
    }
}

/// `f`'s spells, one line each with what it costs: ready, recharging (seconds left) or
/// too dear for what `f` has left, greyed out; the one it is set on casting in bronze.
/// Its weapon's auto attack, cast only once nothing else is affordable and of use, says so
/// on hover.
fn spells(ui: &mut egui::Ui, f: &Fighter) {
    let chosen = match f.action {
        lanista_core::ai::Action::Cast { spell, .. } => Some(spell),
        _ => None,
    };
    let text = ui.visuals().text_color();
    let weak = ui.visuals().weak_text_color();
    let bronze = ui.visuals().warn_fg_color;
    for (k, spell) in f.spells.iter().enumerate() {
        let cooldown = f.cooldowns.get(k).copied().unwrap_or(0);
        let status = if cooldown > 0 {
            tr!("spell-recharging", seconds = tenths(cooldown))
        } else if f.can_afford(k) {
            tr!("spell-ready")
        } else {
            tr!("spell-too-dear")
        };
        let ready = cooldown == 0 && f.can_afford(k);
        let mut name = egui::RichText::new(&spell.name).small();
        name = if chosen == Some(k) {
            name.strong().color(bronze)
        } else {
            name.color(if ready { text } else { weak })
        };
        ui.horizontal(|ui| {
            let label = ui.label(name);
            if f.auto_attack == Some(k) {
                label.on_hover_text(tr!("spell-auto-attack"));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let color = if ready { text } else { weak };
                ui.label(egui::RichText::new(status).small().color(color));
                let cost = cost_text(&spell.cost);
                if !cost.is_empty() {
                    ui.label(egui::RichText::new(cost).small().color(weak));
                }
            });
        });
    }
}

/// What a spell costs, its mana, endurance and elements, the free ones left out.
pub(crate) fn cost_text(cost: &Cost) -> String {
    [
        (cost.mana, "cost-mana"),
        (cost.endurance, "cost-endurance"),
        (cost.elements, "cost-elements"),
    ]
    .into_iter()
    .filter(|&(amount, _)| amount > 0)
    .map(|(amount, key)| tr!(key, amount = amount))
    .collect::<Vec<_>>()
    .join(" ")
}

/// `ticks` in seconds with one decimal, rounded up, a comma before it: « 1,4 ».
pub(crate) fn tenths(ticks: u32) -> String {
    let tenths = (u64::from(ticks) * 10).div_ceil(u64::from(TICKS_PER_SECOND));
    format!("{},{}", tenths / 10, tenths % 10)
}

/// `ticks` in minutes and seconds, the seconds rounded up: « 0:59 ».
pub(super) fn clock(ticks: u32) -> String {
    let seconds = ticks.div_ceil(TICKS_PER_SECOND);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Where `f` was hit this fight, laid out like a body: the hit points lost on each
/// part, redder the closer to half its max they are; a severed part struck through, an
/// injured one, from before the fight, on bronze (red if lasting), its injuries on hover.
fn anatomy(ui: &mut egui::Ui, log: &[Event], f: &Fighter) {
    use Location::{Arm, Body, Head, Leg};
    let rows = [
        [None, Some(Head), None],
        [Some(Arm(Side::Left)), Some(Body), Some(Arm(Side::Right))],
        [Some(Leg(Side::Left)), None, Some(Leg(Side::Right))],
    ];
    let red = ui.visuals().error_fg_color;
    let text = ui.visuals().text_color();
    let bronze = ui.visuals().warn_fg_color;
    let dark = ui.visuals().extreme_bg_color;
    // A third of the sheet a column, each part's name on one line.
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    let column = SHEET_WIDTH / 3.0;
    ui.spacing_mut().item_spacing.x = 0.0;
    egui::Grid::new(("anatomy", f.id.0))
        .min_col_width(column)
        .max_col_width(column)
        .show(ui, |ui| {
            for row in rows {
                for part in row {
                    let Some(part) = part else {
                        ui.label("");
                        continue;
                    };
                    let damage = part_damage(log, f.id, part);
                    let percent = u64::from(damage) * 200 / u64::from(f.stats.hp.max(1));
                    let share = f32::from(u8::try_from(percent.min(100)).unwrap_or(100)) / 100.0;
                    let injuries: Vec<_> = f
                        .condition
                        .injuries
                        .iter()
                        .filter(|i| i.location == part && !i.is_lost())
                        .collect();
                    let mut name = egui::RichText::new(part_name(part)).small();
                    if f.has_lost(part) {
                        name = name.strikethrough().color(red);
                    } else if !injuries.is_empty() {
                        let lasting = injuries.iter().any(|i| i.is_permanent());
                        let back = if lasting { red } else { bronze };
                        name = name.background_color(back).color(dark);
                        // Underlined too, for whoever cannot tell the red from the bronze.
                        if lasting {
                            name = name.underline();
                        }
                    }
                    ui.vertical_centered(|ui| {
                        let label = ui.label(name);
                        if !injuries.is_empty() {
                            let texts: Vec<_> =
                                injuries.iter().map(|&&i| part_injury_text(i)).collect();
                            label.on_hover_text(texts.join(
                                "
",
                            ));
                        }
                        ui.label(
                            egui::RichText::new(damage.to_string())
                                .color(text.lerp_to_gamma(red, share)),
                        );
                    });
                }
                ui.end_row();
            }
        });
}

/// What lasts on `f` now, a line each with the seconds left, whether it is a wound and
/// what it does, on hover: down stunned, each part bleeding, its accuracy lost.
pub(super) fn states(f: &Fighter) -> Vec<(String, bool, String)> {
    let mut lines = Vec::new();
    if !f.is_fighting() {
        return lines;
    }
    if f.stunned_ticks > 0 {
        lines.push((
            tr!("state-stunned", seconds = tenths(f.stunned_ticks)),
            false,
            tr!("state-stunned-hint"),
        ));
    }
    for lasting in &f.effects {
        let seconds = tenths(lasting.ticks_left);
        lines.push(match lasting.effect {
            Effect::Bleeding { part, .. } => (
                tr!(
                    "state-bleeding",
                    part = part_name(part).to_lowercase(),
                    seconds = seconds
                ),
                true,
                tr!("state-bleeding-hint"),
            ),
            Effect::Blinded { percent } => (
                tr!("state-blinded", percent = percent, seconds = seconds),
                false,
                tr!("state-blinded-hint"),
            ),
            Effect::Trapped { damage_percent } => (
                tr!("state-trapped", percent = damage_percent, seconds = seconds),
                false,
                tr!("state-trapped-hint", percent = damage_percent),
            ),
            Effect::Poisoned { hp_percent, .. } => (
                tr!("state-poisoned", percent = hp_percent, seconds = seconds),
                true,
                tr!("state-poisoned-hint"),
            ),
            Effect::Paralysed => (
                tr!("state-paralysed", seconds = seconds),
                false,
                tr!("state-paralysed-hint"),
            ),
        });
    }
    lines
}

/// Hit points `id` lost on `part` in `log`: hits and mine blasts landing on it, and its
/// bleeding.
pub(super) fn part_damage(log: &[Event], id: FighterId, part: Location) -> u32 {
    log.iter()
        .filter_map(|e| match e.kind {
            EventKind::Cast {
                target,
                damage,
                part: Some(p),
                ..
            }
            | EventKind::Blast {
                target,
                damage,
                part: Some(p),
                ..
            }
            | EventKind::Bled {
                fighter: target,
                damage,
                part: p,
                ..
            } if target == id && p == part => Some(damage),
            _ => None,
        })
        .sum()
}
