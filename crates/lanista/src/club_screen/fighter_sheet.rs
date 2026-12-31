//! A fighter's sheet: its header between the fighters around it, its profile, its condition and
//! its history.

use lanista_core::design_data::DesignData;
use lanista_core::fighter::Stats;
use lanista_core::fighter::career::{CareerFighter, Record, Status};
use lanista_core::fighter::fame::Fame;
use lanista_core::fighter::form::Form;
use lanista_core::fighter::injury::Side;
use lanista_core::fighter::morale::Morale;
use lanista_core::fighter::retirement::too_maimed;
use lanista_core::market::{ease_seen, personality_seen};
use lanista_core::relations::{Club, MAX_SCORE};
use lanista_core::staff::Scouting;
use lanista_core::state::GameState;
use macroquad::prelude::*;
use reesch::egui;

use super::fights::injury_icon;
use super::widgets::{arrow_link, chip, meter, meter_sized, section, week_card};
use crate::lang::tr;
use crate::portrait::{self, Shot};
use crate::texts::{
    fighter_name, illness_effect, illness_text, injury_effect, injury_text, loadout_name,
    origin_place, potential_text, range_texts, stat_names, temperament_name, temperament_text,
    trait_memory, trait_name, trait_text,
};
use crate::theme::{self, Icon};

/// Width of a fighter's page under which its three columns no longer fit side by side.
pub(super) const SHEET_WIDE: f32 = PROFILE_WIDTH + WEEK_WIDTH + 380.0;
/// Width of a fighter's stats column, its bars, names and values.
const PROFILE_WIDTH: f32 = 400.0;
/// Width of a fighter's week column.
pub(super) const WEEK_WIDTH: f32 = 480.0;
/// Width of the gauges across the top of a fighter's page.
const GAUGE_WIDTH: f32 = 100.0;
/// Side of the fighter's picture on its page: five times its drawing's.
const PORTRAIT: f32 = 160.0;
/// Room a place's fee keeps on the right of its row.
pub(super) const FEE_WIDTH: f32 = 70.0;

/// `profile`, `history` and `week` side by side down the rest of the page, the history
/// taking what the two others leave; each kept to its own strip, what overflows it
/// cut, so that none pushes the next out of the window.
pub(super) fn three_columns(
    ui: &mut egui::Ui,
    profile: impl FnOnce(&mut egui::Ui),
    history: impl FnOnce(&mut egui::Ui),
    week: impl FnOnce(&mut egui::Ui),
) {
    let all = ui.available_rect_before_wrap();
    // Room on each side of a separator.
    let gap = 12.0;
    let middle = all.width() - PROFILE_WIDTH - WEEK_WIDTH - 4.0 * gap;
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    let rect = |left: f32, width: f32| {
        egui::Rect::from_min_size(egui::pos2(left, all.top()), egui::vec2(width, all.height()))
    };
    let mut left = all.left();
    strip(ui, rect(left, PROFILE_WIDTH), profile);
    left += PROFILE_WIDTH + gap;
    ui.painter().vline(left, all.y_range(), stroke);
    left += gap;
    strip(ui, rect(left, middle), history);
    left += middle + gap;
    ui.painter().vline(left, all.y_range(), stroke);
    left += gap;
    strip(ui, rect(left, WEEK_WIDTH), week);
    ui.allocate_rect(all, egui::Sense::hover());
}

/// `add` drawn within `rect`, what overflows it cut, without widening the page.
fn strip(ui: &mut egui::Ui, rect: egui::Rect, add: impl FnOnce(&mut egui::Ui)) {
    let mut strip = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    strip.set_clip_rect(rect.intersect(ui.clip_rect()));
    add(&mut strip);
}

/// A block `width` wide as high as the row, filled by `add` from its top.
fn column(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let layout = egui::Layout::top_down(egui::Align::Min);
    let size = egui::vec2(width, ui.available_height());
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.set_width(width);
        add(ui);
    })
    .response
}

/// The club's fighters before and after the active fighter `index`, as the roster
/// lists them.
pub(super) fn neighbours(state: &GameState, index: usize) -> [Option<usize>; 2] {
    let active = |&i: &usize| state.fighters[i].status == Status::Active;
    let before = (0..index).rev().find(active);
    let after = (index + 1..state.fighters.len()).find(active);
    [before, after]
}

/// The top of a fighter's page: back to the list, the fighter before it, who it is,
/// its gauges, its record, the fighter after it. Returns whether the list was asked
/// for, and the fighter clicked on either side.
pub(super) fn sheet_header(
    ui: &mut egui::Ui,
    index: usize,
    f: &CareerFighter,
    [before, after]: [Option<(usize, String)>; 2],
    data: &DesignData,
) -> (bool, Option<usize>) {
    let mut list = false;
    let mut goto = None;
    ui.horizontal(|ui| {
        list = ui.button(tr!("back-to-list")).clicked();
        let name = |n: &Option<(usize, String)>| {
            n.as_ref().map_or("", |(_, name)| name.as_str()).to_owned()
        };
        let hint = tr!("sheet-previous", fighter = name(&before));
        if neighbour(ui, before.as_ref(), egui::vec2(-1.0, 0.0), &hint) {
            goto = before.as_ref().map(|(i, _)| *i);
        }
        ui.vertical(|ui| {
            let name = fighter_name(index, f, data);
            ui.heading(tr!("sheet-title", fighter = name, age = f.age));
            identity(ui, f, data);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let hint = tr!("sheet-next", fighter = name(&after));
            if neighbour(ui, after.as_ref(), egui::vec2(1.0, 0.0), &hint) {
                goto = after.as_ref().map(|(i, _)| *i);
            }
            ui.separator();
            // A right-to-left row lays a block across all its room unless told how wide.
            let lines = [
                record_line(&tr!("sheet-career"), f.record),
                record_line(&tr!("sheet-season"), f.season_record),
            ];
            let font = egui::TextStyle::Body.resolve(ui.style());
            let width = lines
                .iter()
                .map(|line| {
                    ui.fonts(|fonts| {
                        let color = egui::Color32::PLACEHOLDER;
                        fonts
                            .layout_no_wrap(line.clone(), font.clone(), color)
                            .size()
                            .x
                    })
                })
                .fold(0.0, f32::max);
            column(ui, width + 1.0, |ui| {
                for line in lines {
                    ui.add(egui::Label::new(line).extend());
                }
            });
            ui.separator();
            condition_gauges(ui, f);
        });
    });
    ui.separator();
    (list, goto)
}

/// The fighter on one side of a page, an arrow along `dir` and its name, the arrow
/// faded without one, `hint` on hover; returns whether the arrow or the name was
/// clicked. In a right-to-left layout the arrow comes first too, on the outside.
fn neighbour(
    ui: &mut egui::Ui,
    fighter: Option<&(usize, String)>,
    dir: egui::Vec2,
    hint: &str,
) -> bool {
    let name = fighter.map_or("", |(_, name)| name.as_str());
    let arrow = arrow_link(ui, fighter.is_some(), dir, hint.to_owned());
    let label = egui::Label::new(egui::RichText::new(name).weak()).sense(egui::Sense::click());
    let named = ui.add(label).on_hover_text(hint).clicked();
    arrow || named
}

/// The fighter's form, morale, fame and tie to the club: a small bar each under its
/// name and value, right to left as laid in the page's top.
fn condition_gauges(ui: &mut egui::Ui, f: &CareerFighter) {
    let tie = f.tie(Club::Player);
    let filled = u32::try_from(tie + MAX_SCORE).unwrap_or(0);
    let gauges = [
        (
            tr!("roster-form"),
            f.form.value(),
            Form::MAX,
            theme::LAUREL,
            f.form.value().to_string(),
            None,
        ),
        (
            tr!("roster-morale"),
            f.morale.value(),
            Morale::MAX,
            theme::SEA,
            f.morale.value().to_string(),
            None,
        ),
        (
            tr!("roster-fame"),
            f.fame.value(),
            Fame::MAX,
            theme::BRONZE,
            f.fame.value().to_string(),
            Some(tr!("roster-fame-hint")),
        ),
        (
            tr!("sheet-tie"),
            filled,
            2 * MAX_SCORE.unsigned_abs(),
            theme::SEA,
            tie.to_string(),
            Some(tr!("sheet-tie-hint")),
        ),
    ];
    for (name, value, max, color, shown, hint) in gauges.into_iter().rev() {
        let response = column(ui, GAUGE_WIDTH, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(name).small().weak());
                ui.label(shown);
            });
            meter_sized(ui, GAUGE_WIDTH, value, max, color, None);
        });
        if let Some(hint) = hint {
            response.on_hover_text(hint);
        }
    }
}

/// "Carrière 3 V · 1 D · 0 N".
fn record_line(period: &str, record: Record) -> String {
    tr!(
        "sheet-record",
        period = period,
        wins = record.wins,
        losses = record.losses,
        draws = record.draws
    )
}

/// The fighter as it enters the arena in `loadout`, in the middle of the column.
pub(super) fn full_portrait(ui: &mut egui::Ui, f: &CareerFighter, loadout: usize) {
    ui.vertical_centered(|ui| portrait::show(ui, f, loadout, (Shot::Whole, PORTRAIT)));
}

/// The fighter's weeks, newest first, a card each.
pub(super) fn history(ui: &mut egui::Ui, weeks: &[(u64, Vec<String>)]) {
    section(ui, &tr!("sheet-history"));
    if weeks.is_empty() {
        ui.label(egui::RichText::new(tr!("sheet-no-history")).weak());
    }
    egui::ScrollArea::vertical()
        .id_salt("history")
        .show(ui, |ui| {
            for (week, lines) in weeks {
                week_card(ui, *week, lines);
            }
        });
}

/// A fighter's sheet, drawn more than written: tags for who it is, bars for its
/// gauges, stats, ease and personality, coloured tags for its record and health. With
/// `scouting`, a fighter out of the club: its stats as the ranges the recruiter sees,
/// the potential it estimates, a « ? » for the ease and personality it does not see.
pub(crate) fn sheet(
    ui: &mut egui::Ui,
    name: &str,
    f: &CareerFighter,
    (best, scouting): (Stats, Option<&Scouting>),
    data: &DesignData,
) {
    ui.heading(tr!("sheet-title", fighter = name, age = f.age));
    identity(ui, f, data);
    egui::ScrollArea::vertical()
        .id_salt("sheet")
        .show(ui, |ui| {
            full_portrait(ui, f, f.loadout);
            section(ui, &tr!("sheet-condition"));
            egui::Grid::new("condition").show(ui, |ui| {
                for (name, value, max, color) in [
                    (tr!("roster-form"), f.form.value(), Form::MAX, theme::LAUREL),
                    (
                        tr!("roster-morale"),
                        f.morale.value(),
                        Morale::MAX,
                        theme::SEA,
                    ),
                    (tr!("roster-fame"), f.fame.value(), Fame::MAX, theme::BRONZE),
                ] {
                    ui.label(name);
                    meter(ui, value, max, color, None);
                    ui.label(value.to_string());
                    ui.end_row();
                }
                let tie = f.tie(Club::Player);
                ui.label(tr!("sheet-tie"))
                    .on_hover_text(tr!("sheet-tie-hint"));
                let filled = u32::try_from(tie + MAX_SCORE).unwrap_or(0);
                meter(ui, filled, 2 * MAX_SCORE.unsigned_abs(), theme::SEA, None);
                ui.label(tie.to_string());
                ui.end_row();
            });
            section(ui, &tr!("record-title"));
            egui::Grid::new("record").show(ui, |ui| {
                for (name, record) in [
                    (tr!("sheet-career"), f.record),
                    (tr!("sheet-season"), f.season_record),
                ] {
                    ui.label(name);
                    record_chips(ui, record);
                    ui.end_row();
                }
            });
            profile(ui, f, (best, scouting), data);
        });
}

/// A fighter's stats (as ranges and a potential with `scouting`, for a fighter out of
/// the club), its ease with each loadout, its personality and its health.
pub(super) fn profile(
    ui: &mut egui::Ui,
    f: &CareerFighter,
    (best, scouting): (Stats, Option<&Scouting>),
    data: &DesignData,
) {
    section(ui, &tr!("sheet-stats"));
    if let Some(scouting) = scouting {
        egui::Grid::new("stats").show(ui, |ui| {
            for (stat, seen) in stat_names().into_iter().zip(range_texts(f, scouting, data)) {
                ui.label(stat);
                ui.label(seen);
                ui.end_row();
            }
            ui.label(tr!("potential"));
            ui.label(potential_text(f, scouting));
            ui.end_row();
        });
    } else {
        stat_meters(ui, f, best, data);
    }
    section(ui, &tr!("sheet-ease-title"));
    if scouting.is_some_and(|s| !ease_seen(f, s)) {
        ui.label("?");
    } else {
        ease_meters(ui, f, data);
    }
    section(ui, &tr!("personality-title"));
    if scouting.is_some_and(|s| !personality_seen(f, s)) {
        ui.label("?");
    } else {
        personality(ui, f);
    }
    section(ui, &tr!("sheet-health"));
    health(ui, f, data);
}

/// A bar for the fighter's ease with each loadout of its class, its own in bold.
fn ease_meters(ui: &mut egui::Ui, f: &CareerFighter, data: &DesignData) {
    egui::Grid::new("ease").show(ui, |ui| {
        let loadouts = data.class(f.class).map_or(0, |c| c.loadouts.len());
        for l in 0..loadouts {
            let name = egui::RichText::new(loadout_name(f, l, data));
            ui.label(if l == f.loadout { name.strong() } else { name });
            meter(ui, f.ease_with(l), 100, theme::BRONZE, None);
            ui.label(f.ease_with(l).to_string());
            ui.end_row();
        }
    });
}

/// The fighter's temperament and traits, what each does.
fn personality(ui: &mut egui::Ui, f: &CareerFighter) {
    let temperament = f.personality.temperament;
    ui.label(egui::RichText::new(temperament_name(temperament)).strong());
    ui.label(temperament_text(temperament));
    for &t in &f.traits {
        ui.label(egui::RichText::new(trait_name(t)).strong());
        ui.label(trait_text(t));
        if let Some(memory) = trait_memory(f, t) {
            ui.label(memory);
        }
    }
}

/// Where a fighter comes from, its hand, its loadout and, once its career is over,
/// why: one tag each.
fn identity(ui: &mut egui::Ui, f: &CareerFighter, data: &DesignData) {
    let rules = &data.fighter;
    ui.horizontal_wrapped(|ui| {
        if let Some(origin) = origin_place(f, data) {
            chip(ui, Icon::Origin, origin);
        }
        let hand = match f.dominant_hand {
            _ if f.ambidextrous => tr!("sheet-ambidextrous"),
            Side::Right => tr!("sheet-right-handed"),
            Side::Left => tr!("sheet-left-handed"),
        };
        chip(ui, Icon::Hand, hand);
        chip(ui, Icon::Loadout, loadout_name(f, f.loadout, data))
            .on_hover_text(tr!("sheet-loadout"));
        let status = match f.status {
            Status::Active => None,
            Status::Retired if too_maimed(&f.injuries, &rules.retirement) => {
                Some((tr!("sheet-retired-maimed"), Icon::Scar))
            }
            Status::Retired => Some((tr!("sheet-retired"), Icon::Retired)),
            Status::Dead => Some((tr!("sheet-dead"), Icon::Dead)),
            Status::Sold => Some((tr!("sheet-sold"), Icon::Purse)),
            Status::Released => Some((tr!("sheet-released"), Icon::Released)),
        };
        if let Some((text, icon)) = status {
            chip(ui, icon, text);
        }
    });
}

/// The best trained value of each stat among the world's active fighters: the club's,
/// the rival clubs' and the free agents.
pub(super) fn best_stats(state: &GameState) -> Stats {
    state
        .fighters
        .iter()
        .chain(state.rivals.iter().flat_map(|r| &r.fighters))
        .chain(&state.free_agents)
        .filter(|f| f.status == Status::Active)
        .fold(Stats::default(), |best, f| best.zip(f.stats, u32::max))
}

/// Each stat as a bar: faded up to its trained value, full up to what it fights with,
/// full against `best`, the world's best trained value; then the value, and what
/// injuries or form take off it in red.
fn stat_meters(ui: &mut egui::Ui, f: &CareerFighter, best: Stats, data: &DesignData) {
    let fighting = f.fighting_stats(&data.fighter).to_array();
    egui::Grid::new("stats").show(ui, |ui| {
        for (((name, trained), now), best) in stat_names()
            .into_iter()
            .zip(f.stats.to_array())
            .zip(fighting)
            .zip(best.to_array())
        {
            ui.label(name);
            meter(ui, now, best, theme::BRONZE, Some(trained)).on_hover_text(tr!(
                "sheet-stat-hover",
                trained = trained,
                fighting = now,
                best = best
            ));
            ui.horizontal(|ui| {
                ui.label(trained.to_string());
                if now != trained {
                    let change = i64::from(now) - i64::from(trained);
                    let color = if change < 0 {
                        theme::BLOOD
                    } else {
                        theme::LAUREL
                    };
                    ui.label(
                        egui::RichText::new(format!("{change:+}"))
                            .small()
                            .color(color),
                    );
                }
            });
            ui.end_row();
        }
    });
}

/// Wins, losses and draws as tags: a laurel, a broken sword, a balance.
pub(super) fn record_chips(ui: &mut egui::Ui, record: Record) {
    ui.horizontal(|ui| {
        chip(ui, Icon::Win, tr!("record-wins", count = record.wins));
        chip(ui, Icon::Loss, tr!("record-losses", count = record.losses));
        chip(ui, Icon::Draw, tr!("record-draws", count = record.draws));
    });
}

/// « En bonne santé », or a tag for each injury and one for an illness, what each
/// takes off the stats on hover.
fn health(ui: &mut egui::Ui, f: &CareerFighter, data: &DesignData) {
    ui.horizontal_wrapped(|ui| {
        if f.injuries.is_empty() && f.illness.is_none() {
            chip(ui, Icon::Fit, tr!("sheet-healthy"));
        }
        for &injury in &f.injuries {
            chip(
                ui,
                injury_icon(injury),
                injury_text(injury, f.dominant_hand),
            )
            .on_hover_text(injury_effect(injury, f.dominant_hand, data));
        }
        if let Some(illness) = f.illness {
            chip(ui, Icon::Illness, illness_text(illness))
                .on_hover_text(illness_effect(illness, data));
        }
    });
}
