//! Small pieces shared by the views: columns, tabs, links, the calendar's cells, sections,
//! chips and meters.

use lanista_core::calendar::{CalendarRules, Date, SeasonPhase};
use macroquad::prelude::*;
use reesch::egui;

use super::colosseums::arrow;
use crate::lang::tr;
use crate::theme::{self, Icon};

/// Width a column of a fighter's page needs, side by side with the other.
const PAGE_COLUMN_WIDTH: f32 = 400.0;

/// `left` and `right` in two columns, or one under the other when the width cannot
/// hold both, at a large interface, scrolled down together.
pub(super) fn side_by_side(
    ui: &mut egui::Ui,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    if ui.available_width() >= 2.0 * PAGE_COLUMN_WIDTH {
        ui.columns(2, |columns| {
            left(&mut columns[0]);
            right(&mut columns[1]);
        });
    } else {
        egui::ScrollArea::vertical()
            .id_salt("stacked")
            .show(ui, |ui| {
                left(ui);
                ui.separator();
                right(ui);
            });
    }
}

/// Room the top bar's second row keeps beside the views' tabs: the arrows, the
/// separators and the encyclopedia.
pub(super) const TABS_RESERVE: f32 = 120.0;

/// Width of a row of tabs named `names`, as the top bar lays them out in `ui`.
pub(super) fn tabs_width<'a>(ui: &egui::Ui, names: impl Iterator<Item = &'a str>) -> f32 {
    let spacing = ui.spacing();
    let around = 2.0 * spacing.button_padding.x + spacing.item_spacing.x;
    names
        .map(|name| {
            let text = egui::WidgetText::from(name);
            let galley = text.into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Button,
            );
            galley.size().x + around
        })
        .sum()
}

/// An arrow along `dir` to click, `text` shown on hover, faded when not `enabled`.
pub(super) fn arrow_link(ui: &mut egui::Ui, enabled: bool, dir: egui::Vec2, text: String) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        let color = ui.visuals().text_color();
        arrow(ui, dir, color)
            .on_hover_text(text)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    })
    .inner
}

/// One week of a fighter's history in a frame: the week in bronze beside what it did,
/// what came of it below in small print.
pub(super) fn week_card(ui: &mut egui::Ui, week: u64, lines: &[String]) {
    egui::Frame::group(ui.style())
        .fill(ui.visuals().extreme_bg_color)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut lines = lines.iter();
            ui.horizontal(|ui| {
                let title = tr!("week-title", week = week);
                ui.label(egui::RichText::new(title).strong().color(theme::BRONZE));
                if let Some(what) = lines.next() {
                    ui.strong(what);
                }
            });
            for line in lines {
                ui.label(egui::RichText::new(line).small());
            }
        });
}

/// A week of the season's calendar, `side` wide and high: its number on its phase's
/// colour, faded once played, ringed when it is `today`; its date and phase on hover.
pub(super) fn week_cell(
    ui: &mut egui::Ui,
    date: Date,
    today: Date,
    side: f32,
    rules: &CalendarRules,
) {
    let phase = date.phase(rules);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    let played = date < today;
    let mut fill = phase_color(phase);
    if played {
        fill = fill.gamma_multiply(0.3);
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, fill);
    if date == today {
        let ring = egui::Stroke::new(3.0_f32, ui.visuals().text_color());
        painter.rect_stroke(rect, 4.0, ring, egui::StrokeKind::Outside);
    }
    let ink = if played {
        ui.visuals().weak_text_color()
    } else {
        theme::INK
    };
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        date.week.to_string(),
        egui::FontId::proportional(14.0),
        ink,
    );
    response.on_hover_text(tr!(
        "top-date",
        season = date.season,
        week = date.week,
        phase = phase_key(phase)
    ));
}

/// The key of `phase` in the language files.
pub(super) fn phase_key(phase: SeasonPhase) -> &'static str {
    match phase {
        SeasonPhase::Competition => "competition",
        SeasonPhase::GreatEvent => "great-event",
        SeasonPhase::OffSeason => "off-season",
    }
}

/// The colour of `phase` in the season's calendar.
pub(super) fn phase_color(phase: SeasonPhase) -> egui::Color32 {
    match phase {
        SeasonPhase::Competition => theme::BRONZE,
        SeasonPhase::GreatEvent => theme::BLOOD,
        SeasonPhase::OffSeason => theme::SEA,
    }
}

/// A section of a sheet: its name in bronze over a rule.
pub(super) fn section(ui: &mut egui::Ui, name: &str) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new(name).strong().color(theme::BRONZE));
    ui.separator();
}

/// Horizontal margin inside a tag's plaque, its border included.
const CHIP_MARGIN: i8 = 8;

/// Room between a tag's icon and its text.
pub(super) const CHIP_ICON_GAP: f32 = 4.0;

/// A tag: `icon` and its text on one line, on the plaque every tag shares.
pub(super) fn chip(
    ui: &mut egui::Ui,
    icon: impl Into<Option<Icon>>,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let galley = chip_galley(ui, text);
    chip_of(ui, icon.into(), galley)
}

/// A tag as `chip` draws it, first going to the next row of a wrapping layout when it
/// does not fit on this one. Not for a grid's cell: a new row there is the grid's.
pub(super) fn wrapped_chip(
    ui: &mut egui::Ui,
    icon: impl Into<Option<Icon>>,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let icon = icon.into();
    let galley = chip_galley(ui, text);
    let icon_width = icon.map_or(0.0, |_| theme::ICON_SIZE + CHIP_ICON_GAP);
    let width = galley.size().x + icon_width + 2.0 * f32::from(CHIP_MARGIN);
    let row_started = ui.cursor().min.x > ui.max_rect().min.x;
    // `available_width` is a whole row's in a wrapping layout, not what is left of it.
    if row_started && width > ui.available_size_before_wrap().x {
        ui.end_row();
    }
    chip_of(ui, icon, galley)
}

/// A tag's text laid out on one line.
fn chip_galley(ui: &egui::Ui, text: impl Into<egui::WidgetText>) -> std::sync::Arc<egui::Galley> {
    text.into().into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    )
}

fn chip_of(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    galley: std::sync::Arc<egui::Galley>,
) -> egui::Response {
    let plaque = theme::Frame::Plaque.get(ui.ctx());
    // Reserved first so that the plaque is painted under the contents.
    let slot = ui.painter().add(egui::Shape::Noop);
    let response = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(CHIP_MARGIN, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = CHIP_ICON_GAP;
                if let Some(icon) = icon {
                    ui.add(icon.image(ui.ctx()));
                }
                ui.label(galley);
            });
        })
        .response;
    ui.painter().set(slot, plaque.shape(response.rect));
    response
}

/// Width of the sheet's bars: room for the name and value beside them on the Steam Deck.
const METER_WIDTH: f32 = 200.0;

/// A thin bar filled to `value` out of `max` in `color`; with `behind`, faded up to it
/// first, for a value `value` falls short of.
pub(super) fn meter(
    ui: &mut egui::Ui,
    value: u32,
    max: u32,
    color: egui::Color32,
    behind: Option<u32>,
) -> egui::Response {
    meter_sized(ui, METER_WIDTH, value, max, color, behind)
}

/// A bar as `meter` draws it, `width` wide.
pub(super) fn meter_sized(
    ui: &mut egui::Ui,
    width: f32,
    value: u32,
    max: u32,
    color: egui::Color32,
    behind: Option<u32>,
) -> egui::Response {
    let size = egui::vec2(width, 12.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let filled = |share: f32| {
        let mut part = rect;
        part.set_width(rect.width() * share);
        part
    };
    if let Some(behind) = behind {
        painter.rect_filled(
            filled(fraction(behind, max)),
            4.0,
            color.gamma_multiply(0.35),
        );
    }
    painter.rect_filled(filled(fraction(value, max)), 4.0, color);
    response
}

/// `value` out of `max`, at most 1.
pub(super) fn fraction(value: u32, max: u32) -> f32 {
    let share = f32::from(u16::try_from(value).unwrap_or(u16::MAX))
        / f32::from(u16::try_from(max.max(1)).unwrap_or(u16::MAX));
    share.min(1.0)
}

/// A bar of `color`, `value` full out of `max`, its name and value over it.
pub(crate) fn gauge(ui: &mut egui::Ui, name: &str, value: u32, max: u32, color: egui::Color32) {
    let fraction = fraction(value, max);
    // Empty, egui's bar keeps a round end as wide as it is high.
    let color = if value == 0 {
        egui::Color32::TRANSPARENT
    } else {
        color
    };
    ui.add(
        egui::ProgressBar::new(fraction)
            .fill(color)
            .text(format!("{name} {value}")),
    );
}
