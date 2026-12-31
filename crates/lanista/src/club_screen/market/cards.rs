//! The market's card: the fighter whose row was clicked, what the recruiter sees of it
//! and the moves it allows.

use lanista_core::colosseum::Contender;
use lanista_core::design_data::DesignData;
use lanista_core::fighter::career::{CareerFighter, Status};
use lanista_core::market::{Move, Target, personality_seen, stat_ranges};
use lanista_core::staff::Scouting;
use lanista_core::state::GameState;
use reesch::egui;

use super::{
    BAND_FILL, BAND_LABEL_WIDTH, BAND_TEXT_WIDTH, Pick, asked_wage_text, contract_cell, display,
    estimate, flip, header_text, observe_label, observed_text, sale_actions, sale_status_cell,
    same_fighter,
};
use crate::club_screen::ClubScreen;
use crate::lang::tr;
use crate::portrait::{self, Shot};
use crate::texts::{
    class_name, club_name, potential_text, range_texts, stage_name, stat_names, temperament_name,
    unsellable_text,
};
use crate::theme::{self};

/// Side of the fighter's picture on its card: three times its drawing's.
const PORTRAIT: f32 = 96.0;

impl ClubScreen {
    /// The card of a free agent or a rival club's fighter: its club, who it is, how
    /// long it was observed, its estimated value, what the recruiter sees of it face to
    /// face with one of the club's, its potential, temperament and wage, its standings,
    /// then its moves at the bottom; returns what was clicked.
    pub(super) fn outside_card(
        &self,
        ui: &mut egui::Ui,
        target: Target,
        moves: &mut Vec<Move>,
        compared: &mut Option<usize>,
    ) -> Option<Pick> {
        let data = &self.data;
        let state = &self.state;
        let (f, contender) = match target {
            Target::FreeAgent(a) => (state.free_agents.get(a), Contender::FreeAgent(a)),
            Target::Rival(id) => (state.rival_fighter(id), Contender::Rival(id)),
        };
        let Some(f) = f.filter(|f| f.status == Status::Active) else {
            pick_hint(ui);
            return None;
        };
        let estimate = estimate(f, data);
        let mut pick = None;
        egui::TopBottomPanel::bottom("market card moves")
            .show_separator_line(false)
            .show_inside(ui, |ui| {
                pick = outside_moves(ui, (target, f), (state, moves), estimate, data);
            });
        let scouting = state.scouting(data);
        egui::ScrollArea::vertical()
            .id_salt("market card")
            .show(ui, |ui| {
                ui.add_space(6.0);
                match target {
                    Target::FreeAgent(_) => {
                        ui.label(header_text(&tr!("market-free-agent")));
                    }
                    Target::Rival(id) => {
                        let club = club_name(id.club, state).to_uppercase();
                        if ui.link(egui::RichText::new(club).small()).clicked() {
                            pick = Some(Pick::Club(id.club));
                        }
                    }
                }
                card_title(ui, f, data);
                ui.horizontal_wrapped(|ui| {
                    let seen = f.observed_weeks > 0;
                    pill(ui, observed_text(f), seen.then_some(theme::BRONZE));
                    if let Target::Rival(_) = target {
                        let value = tr!("estimated-value-of", value = estimate);
                        pill(ui, value, Some(theme::BRONZE));
                    }
                });
                crate::club_screen::record_chips(ui, f.record);
                ui.add_space(10.0);
                let mine = scouted_title(ui, compared, state);
                range_bands(ui, f, mine, (state, &scouting), data);
                if let Some(mine) = mine {
                    let name = stage_name(&mine.name);
                    let hint = tr!("market-band-hint", fighter = name);
                    ui.label(egui::RichText::new(hint).small().weak());
                }
                ui.add_space(8.0);
                let temperament = if personality_seen(f, &scouting) {
                    temperament_name(f.personality.temperament)
                } else {
                    "?".into()
                };
                boxes(
                    ui,
                    [
                        (tr!("potential"), potential_text(f, &scouting)),
                        (tr!("market-temperament"), temperament),
                        (tr!("terms-wage"), asked_wage_text(f, data)),
                    ],
                );
                ui.add_space(8.0);
                self.outside_standings(ui, contender);
            });
        pick
    }
}

/// A word to pick a fighter in the list, where its card would be.
pub(super) fn pick_hint(ui: &mut egui::Ui) {
    ui.add_space(12.0);
    ui.label(egui::RichText::new(tr!("market-pick")).weak());
}

/// The top of a card: the fighter as it fights, beside its name and its profile.
fn card_title(ui: &mut egui::Ui, f: &CareerFighter, data: &DesignData) {
    ui.horizontal(|ui| {
        portrait::show(ui, f, f.loadout, (Shot::Whole, PORTRAIT));
        ui.vertical(|ui| {
            ui.add_space(PORTRAIT / 4.0);
            ui.heading(stage_name(&f.name));
            card_profile(ui, f, data);
        });
    });
}

/// A fighter's class, age and fame, faded, under its name on the card.
fn card_profile(ui: &mut egui::Ui, f: &CareerFighter, data: &DesignData) {
    let profile = tr!(
        "market-card-profile",
        class = class_name(f, data),
        age = f.age,
        fame = f.fame.value()
    );
    ui.label(egui::RichText::new(profile).weak());
}

/// A rounded tag: in `color` on a lighter wood, or faded on ink without one.
fn pill(ui: &mut egui::Ui, text: String, color: Option<egui::Color32>) {
    let fill = if color.is_some() {
        theme::WOOD_LIGHT
    } else {
        theme::INK
    };
    egui::Frame::new()
        .fill(fill)
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(10, 3))
        .show(ui, |ui| {
            let text = egui::RichText::new(text);
            ui.label(match color {
                Some(c) => text.color(c),
                None => text.weak(),
            });
        });
}

/// A plaque of the bar under the market, its content in a row.
pub(super) fn plaque(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::WOOD)
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| ui.horizontal(add));
}

/// Three boxes side by side, each a faded label over its value.
fn boxes(ui: &mut egui::Ui, items: [(String, String); 3]) {
    ui.columns(3, |columns| {
        for (column, (label, value)) in columns.iter_mut().zip(items) {
            egui::Frame::new()
                .fill(theme::INK)
                .corner_radius(6)
                .inner_margin(8)
                .show(column, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(label).small().weak());
                    ui.label(value);
                });
        }
    });
}

/// The title over the ranges the recruiter sees, with a list of the club's fighters
/// in activity to face them with, the first one until another is chosen; returns the
/// one faced, none when the club has nobody.
fn scouted_title<'a>(
    ui: &mut egui::Ui,
    compared: &mut Option<usize>,
    state: &'a GameState,
) -> Option<&'a CareerFighter> {
    let active: Vec<(usize, &CareerFighter)> = (0..)
        .zip(&state.fighters)
        .filter(|(_, f)| f.status == Status::Active)
        .collect();
    let mine = active
        .iter()
        .find(|(i, _)| Some(*i) == *compared)
        .or(active.first())
        .copied();
    ui.horizontal(|ui| {
        let title = display(ui, tr!("market-scouted"), 16.0);
        ui.label(title.color(theme::BRONZE));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let Some((faced, f)) = mine else { return };
            egui::ComboBox::from_id_salt("market compared")
                .selected_text(stage_name(&f.name))
                .show_ui(ui, |ui| {
                    for &(i, f) in &active {
                        if ui
                            .selectable_label(i == faced, stage_name(&f.name))
                            .clicked()
                        {
                            *compared = Some(i);
                        }
                    }
                });
            ui.label(egui::RichText::new(tr!("market-faced-with")).small().weak());
        });
    });
    mine.map(|(_, f)| f)
}

/// Each stat the recruiter sees of `f` as a band over its range, on a scale of the
/// world's best, `mine`'s value as a pale mark, the range in figures beside it; a
/// « ? » for a stat not seen.
fn range_bands(
    ui: &mut egui::Ui,
    f: &CareerFighter,
    mine: Option<&CareerFighter>,
    (state, scouting): (&GameState, &Scouting),
    data: &DesignData,
) {
    let best = crate::club_screen::best_stats(state).to_array();
    let ranges = stat_ranges(f, &data.economy.market, scouting);
    let mine = mine.map(|m| m.stats.to_array());
    let rows = stat_names()
        .into_iter()
        .zip(ranges)
        .zip(range_texts(f, scouting, data))
        .zip(best)
        .enumerate();
    ui.spacing_mut().item_spacing.y = 9.0;
    let label = |ui: &mut egui::Ui, w: f32, text: egui::RichText, align: egui::Align| {
        let size = egui::vec2(w, ui.spacing().interact_size.y);
        let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_align(align);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout))
            .label(text);
    };
    for (k, (((name, range), text), best)) in rows {
        ui.horizontal(|ui| {
            label(
                ui,
                BAND_LABEL_WIDTH,
                egui::RichText::new(name),
                egui::Align::Min,
            );
            let width = ui.available_width() - BAND_TEXT_WIDTH - ui.spacing().item_spacing.x;
            let size = egui::vec2(width, 10.0);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 5.0, theme::INK);
            let own = mine.and_then(|m| m.get(k).copied());
            let high = range.map_or(0, |(_, high)| high);
            let max = best.max(high).max(own.unwrap_or(0)).max(1);
            let x = |v: u32| rect.left() + rect.width() * crate::club_screen::fraction(v, max);
            if let Some((low, high)) = range {
                let to = x(high).max(x(low) + 4.0);
                let band = egui::Rect::from_x_y_ranges(x(low)..=to, rect.y_range());
                painter.rect_filled(band, 5.0, BAND_FILL);
            }
            if let Some(own) = own {
                let center = egui::pos2(x(own), rect.center().y);
                let mark = egui::Rect::from_center_size(center, egui::vec2(3.0, 18.0));
                painter.rect_filled(mark, 1.0, theme::PARCHMENT);
            }
            let text = egui::RichText::new(text).weak();
            label(ui, BAND_TEXT_WIDTH, text, egui::Align::Max);
        });
    }
}

/// A wide button for the card's main move, in bronze, or shown chosen once it is;
/// whether it was clicked. Only a chosen one may be clicked when not `enabled`.
fn primary_button(ui: &mut egui::Ui, text: String, chosen: bool, enabled: bool) -> bool {
    let (color, fill) = if chosen {
        (theme::BRONZE, theme::WOOD_LIGHT)
    } else {
        (theme::INK, theme::BRONZE)
    };
    let text = egui::RichText::new(text).strong().color(color);
    let button = egui::Button::new(text)
        .fill(fill)
        .selected(chosen)
        .min_size(egui::vec2(ui.available_width(), 40.0));
    ui.add_enabled(enabled || chosen, button).clicked()
}

/// The moves at the bottom of the card of a fighter out of the club: to recruit it or
/// negotiate for it, to observe it, to open its whole sheet; returns what was clicked.
fn outside_moves(
    ui: &mut egui::Ui,
    (target, f): (Target, &CareerFighter),
    (state, moves): (&GameState, &mut Vec<Move>),
    estimate: u32,
    data: &DesignData,
) -> Option<Pick> {
    let mut pick = None;
    ui.add_space(6.0);
    match target {
        Target::FreeAgent(a) => {
            let sign = Move::Sign(a, GameState::asked_terms(f, data));
            let chosen = moves.iter().copied().find(|&m| same_fighter(m, sign));
            let allowed = state.may_move(sign, data) && state.can_hire(data);
            let label = tr!("sign-for", wage = asked_wage_text(f, data));
            if primary_button(ui, label, chosen.is_some(), allowed) {
                pick = Some(Pick::Terms(chosen.unwrap_or(sign)));
            }
        }
        Target::Rival(id) => {
            let offered = moves
                .iter()
                .any(|m| matches!(m, Move::Offer(o, _) if *o == id));
            let label = tr!("negotiate-from", value = estimate);
            if primary_button(ui, label, offered, true) {
                pick = Some(Pick::Negotiate(id, estimate));
            }
        }
    }
    ui.columns(2, |columns| {
        let observe = Move::Observe(target);
        let size = egui::vec2(columns[0].available_width(), 30.0);
        let button = egui::Button::new(observe_label(f))
            .selected(moves.contains(&observe))
            .min_size(size);
        if columns[0].add(button).clicked() {
            flip(moves, observe);
        }
        let sheet = egui::Button::new(tr!("market-full-sheet")).min_size(size);
        if columns[1].add(sheet).clicked() {
            pick = Some(Pick::Open(target));
        }
    });
    let note = match target {
        Target::FreeAgent(_) => tr!("market-free-agents"),
        Target::Rival(_) => tr!("market-offer-answer"),
    };
    ui.label(egui::RichText::new(note).small().weak());
    ui.add_space(6.0);
    pick
}

/// The card of the club's fighter `i`: who it is, its contract, whether it is for
/// sale, then its moves: to put on the transfer list or take off it, to make not for
/// sale or for sale again, the rival clubs' offers to accept or refuse, to renew in its
/// contract's last season on terms to offer, or to release, and its whole sheet at the
/// bottom; returns what was clicked.
pub(super) fn club_card(
    ui: &mut egui::Ui,
    i: usize,
    state: &GameState,
    moves: &mut Vec<Move>,
    data: &DesignData,
) -> Option<Pick> {
    let Some(f) = state.fighters.get(i).filter(|f| f.status == Status::Active) else {
        pick_hint(ui);
        return None;
    };
    let mut pick = None;
    egui::TopBottomPanel::bottom("market club card moves")
        .show_separator_line(false)
        .show_inside(ui, |ui| {
            ui.add_space(6.0);
            let size = egui::vec2(ui.available_width(), 30.0);
            let sheet = egui::Button::new(tr!("market-full-sheet")).min_size(size);
            if ui.add(sheet).clicked() {
                pick = Some(Pick::Sheet(i));
            }
            ui.add_space(6.0);
        });
    egui::ScrollArea::vertical()
        .id_salt("market club card")
        .show(ui, |ui| {
            ui.add_space(6.0);
            card_title(ui, f, data);
            crate::club_screen::record_chips(ui, f.record);
            ui.add_space(10.0);
            let title = |text: String| egui::RichText::new(text).strong().color(theme::BRONZE);
            ui.label(title(tr!("market-contract")));
            contract_cell(ui, f, state.date(data).season);
            let unsellable = unsellable_text(f, state, data);
            sale_status_cell(ui, i, unsellable.as_deref(), state);
            ui.add_space(10.0);
            ui.label(title(tr!("market-actions")));
            let row = ui.horizontal_wrapped(|ui| {
                sale_actions(ui, (i, f), unsellable.is_none(), state, moves, data)
            });
            if row.inner.is_some() {
                pick = row.inner;
            }
        });
    pick
}
