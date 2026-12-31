//! The market's lists: the free agents, the rival fighters and the club's own, a row
//! each, under headers that sort them.

use lanista_core::colosseum::Contender;
use lanista_core::design_data::DesignData;
use lanista_core::fighter::career::{CareerFighter, Status};
use lanista_core::market::{Move, Target};
use lanista_core::rivals::RivalId;
use lanista_core::state::GameState;
use reesch::egui;

use super::{
    COLUMN_GAP, HEADER_HEIGHT, LIGHT_BLOOD, LIGHT_BRONZE, LIGHT_LAUREL, MarketFilter, MarketSort,
    NAME_MAX_WIDTH, NAME_MIN_WIDTH, Pick, RECORD_BAR_WIDTH, RECORD_TEXT_SIZE, ROW_HEIGHT,
    ROW_HOVER, ROW_PADDING, ROW_STRIPE, SortBy, asked_wage_text, estimate, searched, terms_button,
    toggle,
};
use crate::club_screen::chip;
use crate::club_screen::colosseums::ranked_name;
use crate::lang::tr;
use crate::portrait::{self, Shot};
use crate::texts::{club_name, stage_name, unsellable_text};
use crate::theme::{self, Icon};

/// Side of a fighter's picture in a row: twice its bust's.
const PORTRAIT: f32 = 40.0;

/// A column of a market list after the name's: its width, and whether its figures are
/// aligned right.
type Column = (f32, bool);

/// The free agents' columns after the name: age, fame, record, wage, weeks observed.
const FREE_COLUMNS: [Column; 5] = [
    (44.0, true),
    (60.0, true),
    (132.0, false),
    (80.0, true),
    (70.0, true),
];

/// The rival fighters' columns after the name: age, fame, record, value, wage, weeks
/// observed.
const RIVAL_COLUMNS: [Column; 6] = [
    (44.0, true),
    (60.0, true),
    (132.0, false),
    (80.0, true),
    (80.0, true),
    (70.0, true),
];

/// The club's fighters' columns after the name: age, fame, record, contract, sale.
const SALE_COLUMNS: [Column; 5] = [
    (44.0, true),
    (60.0, true),
    (132.0, false),
    (240.0, false),
    (140.0, false),
];

/// A row of a market list across the whole width, `height` high, its name's cell
/// taking what `columns` leave up to `NAME_MAX_WIDTH`, the columns widened alike to
/// share the rest; striped, framed in bronze when `selected`, clicked
/// anywhere when `sense` says so, a line under it. A list of hundreds fills only the
/// rows on screen. Returns its response, the name's
/// cell and the others; a text too long for its cell is cut.
fn list_row<const N: usize>(
    ui: &mut egui::Ui,
    columns: [Column; N],
    (stripe, selected): (bool, bool),
    (sense, height): (egui::Sense, f32),
) -> (egui::Response, egui::Ui, [egui::Ui; N]) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    let hovered = sense.senses_click() && ui.rect_contains_pointer(rect);
    let fill = if selected {
        theme::WOOD_LIGHT
    } else if hovered {
        ROW_HOVER
    } else if stripe {
        ROW_STRIPE
    } else {
        egui::Color32::TRANSPARENT
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    let line = egui::Stroke::new(1.0_f32, theme::WOOD);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, line);
    if selected {
        let stroke = egui::Stroke::new(1.0_f32, theme::BRONZE);
        painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
    }
    let gaps = COLUMN_GAP * f32::from(u8::try_from(N).unwrap_or(u8::MAX));
    let widths: f32 = columns.iter().map(|c| c.0).sum();
    let room = width - widths - gaps - 2.0 * ROW_PADDING;
    let first = room.clamp(NAME_MIN_WIDTH, NAME_MAX_WIDTH);
    let stretch = 1.0 + (room - first).max(0.0) / widths;
    let columns = columns.map(|(w, right)| (w * stretch, right));
    let mut x = rect.left() + ROW_PADDING;
    let mut cell = |ui: &mut egui::Ui, w: f32, layout: egui::Layout| {
        let rect = egui::Rect::from_x_y_ranges(x..=x + w, rect.y_range());
        x += w + COLUMN_GAP;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        child.style_mut().interaction.selectable_labels = false;
        child.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        child
    };
    let name = cell(ui, first, egui::Layout::left_to_right(egui::Align::Center));
    let cells = columns.map(|(w, right)| {
        let layout = if right {
            egui::Layout::right_to_left(egui::Align::Center)
        } else {
            egui::Layout::left_to_right(egui::Align::Center)
        };
        cell(ui, w, layout)
    });
    (response, name, cells)
}

/// How many fighters a market list shows, of `total` when a search or a filter
/// leaves some out.
fn list_count(ui: &mut egui::Ui, shown: usize, total: Option<usize>) {
    ui.horizontal(|ui| {
        let count = tr!("market-count", count = shown);
        ui.label(egui::RichText::new(count).strong());
        if let Some(total) = total.filter(|&t| t != shown) {
            let of = tr!("market-count-of", total = total);
            ui.label(egui::RichText::new(of).small().weak());
        }
    });
    ui.add_space(4.0);
}

/// The titles' row of a market list: `name` over the names, then each column's
/// title, clicked to sort by it when it has a `SortBy`.
fn list_header<const N: usize>(
    ui: &mut egui::Ui,
    columns: [Column; N],
    titles: [(String, Option<SortBy>); N],
    sort: &mut MarketSort,
) {
    let size = (egui::Sense::hover(), HEADER_HEIGHT);
    let (_, mut name, mut cells) = list_row(ui, columns, (false, false), size);
    name.label(header_text(&tr!("market-col-fighter")));
    for (cell, (title, by)) in cells.iter_mut().zip(titles) {
        match by {
            Some(by) => sort.title(cell, &title, by),
            None => {
                cell.label(header_text(&title));
            }
        }
    }
}

/// A column's title of a market list: small, faded, in capitals.
pub(super) fn header_text(title: &str) -> egui::RichText {
    egui::RichText::new(title.to_uppercase()).small().weak()
}

/// The bust of `fighter`, then its name, in bronze when `picked`, just over the line
/// `below` draws in small print, the two in the middle of the row.
fn name_lines(
    ui: &mut egui::Ui,
    fighter: &CareerFighter,
    (name, picked): (String, bool),
    below: impl FnOnce(&mut egui::Ui),
) {
    portrait::show(ui, fighter, fighter.loadout, (Shot::Bust, PORTRAIT));
    ui.add_space(ROW_PADDING);
    let rect = ui.available_rect_before_wrap();
    let middle = rect.center().y;
    let mut name = egui::RichText::new(name).strong();
    if picked {
        name = name.color(theme::BRONZE);
    }
    let line = |ui: &mut egui::Ui, y: std::ops::RangeInclusive<f32>, align: egui::Align| {
        let rect = egui::Rect::from_x_y_ranges(rect.x_range(), y);
        let layout = egui::Layout::left_to_right(align);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child
    };
    let overlap = 3.0;
    line(ui, rect.top()..=middle + overlap, egui::Align::Max).label(name);
    below(&mut line(
        ui,
        middle - overlap..=rect.bottom(),
        egui::Align::Min,
    ));
}

/// Whether one of the week's `moves` is on `target`.
fn picked(moves: &[Move], target: Target) -> bool {
    moves.iter().any(|&m| match (m, target) {
        (Move::Observe(t), _) => t == target,
        (Move::Sign(a, _), Target::FreeAgent(b)) => a == b,
        (Move::Offer(a, _), Target::Rival(b)) => a == b,
        _ => false,
    })
}

/// A record in figures, wins in green, losses in red, draws faded, with the share of
/// fights won, just over a bar of its wins and losses, the two in the middle of the
/// cell.
fn record_cell(ui: &mut egui::Ui, fighter: &CareerFighter) {
    let r = fighter.record;
    let fights = r.wins + r.losses + r.draws;
    let rate = (r.wins * 100).checked_div(fights).unwrap_or(0);
    let font = egui::FontId::proportional(RECORD_TEXT_SIZE);
    let plain = theme::PARCHMENT;
    let mut job = egui::text::LayoutJob::default();
    for (text, color) in [
        (r.wins.to_string(), LIGHT_LAUREL),
        (" – ".into(), plain),
        (r.losses.to_string(), LIGHT_BLOOD),
        (" – ".into(), plain),
        (r.draws.to_string(), ui.visuals().weak_text_color()),
        (format!(" · {rate} %"), plain),
    ] {
        job.append(&text, 0.0, egui::TextFormat::simple(font.clone(), color));
    }
    let galley = ui.fonts(|f| f.layout_job(job));
    let rect = ui.max_rect();
    let middle = rect.center().y;
    let painter = ui.painter();
    let top = egui::pos2(rect.left(), middle + 2.0 - galley.size().y);
    painter.galley(top, galley, plain);
    let size = egui::vec2(RECORD_BAR_WIDTH.min(rect.width()), 4.0);
    let rect = egui::Rect::from_min_size(egui::pos2(rect.left(), middle + 4.0), size);
    painter.rect_filled(rect, 2.0, theme::INK);
    let won = rect.width() * crate::club_screen::fraction(r.wins, fights);
    let lost = rect.width() * crate::club_screen::fraction(r.losses, fights);
    let left = rect.left();
    let bar = |from: f32, to: f32| egui::Rect::from_x_y_ranges(from..=to, rect.y_range());
    painter.rect_filled(bar(left, left + won), 2.0, theme::LAUREL);
    painter.rect_filled(bar(left + won, left + won + lost), 2.0, theme::BLOOD);
}

/// Age and fame, aligned right.
fn age_fame_cells(age: &mut egui::Ui, fame: &mut egui::Ui, fighter: &CareerFighter) {
    age.label(fighter.age.to_string());
    fame.label(egui::RichText::new(fighter.fame.value().to_string()).strong());
}

/// How many weeks the fighter was observed, faded when never.
fn seen_cell(ui: &mut egui::Ui, fighter: &CareerFighter) {
    match fighter.observed_weeks {
        0 => ui.label(egui::RichText::new("—").weak()),
        n => ui.colored_label(LIGHT_BRONZE, tr!("market-seen-weeks", weeks = n)),
    };
}

/// The free agents on the market `filter` shows, the one `shown` selected, those the
/// week's `moves` are on in bronze; returns the one clicked.
pub(super) fn free_agent_list(
    ui: &mut egui::Ui,
    state: &GameState,
    (moves, shown): (&[Move], Option<Contender>),
    ((filter, search), sort): ((MarketFilter, &str), &mut MarketSort),
    data: &DesignData,
) -> (Option<Pick>, Option<Contender>) {
    let titles = [
        (tr!("roster-age"), Some(SortBy::Age)),
        (tr!("market-col-fame"), Some(SortBy::Fame)),
        (tr!("record-title"), Some(SortBy::Wins)),
        (tr!("market-col-wage"), Some(SortBy::Wage)),
        (tr!("market-seen"), None),
    ];
    let active = (state.free_agents.iter().enumerate()).filter(|(_, f)| f.status == Status::Active);
    let total = active.clone().count();
    let mut rows: Vec<_> = active
        .filter(|(_, f)| filter.shows(f) && searched(search, &[&stage_name(&f.name)]))
        .collect();
    sort.apply(&mut rows, |(_, f)| f, data);
    list_count(ui, rows.len(), Some(total));
    list_header(ui, FREE_COLUMNS, titles, sort);
    ui.spacing_mut().item_spacing.y = 0.0;
    let first = rows.first().map(|&(a, _)| Contender::FreeAgent(a));
    let mut pick = None;
    for (n, (a, f)) in rows.into_iter().enumerate() {
        let contender = Contender::FreeAgent(a);
        let marks = (n % 2 == 1, shown == Some(contender));
        let (row, mut name, [mut age, mut fame, mut record, mut wage, mut seen]) =
            list_row(ui, FREE_COLUMNS, marks, (egui::Sense::click(), ROW_HEIGHT));
        if !ui.is_rect_visible(row.rect) {
            continue;
        }
        let (shown_name, class) = ranked_name(contender, state, data);
        name_lines(
            &mut name,
            f,
            (shown_name, picked(moves, Target::FreeAgent(a))),
            |ui| {
                ui.label(egui::RichText::new(class).small().weak());
            },
        );
        age_fame_cells(&mut age, &mut fame, f);
        record_cell(&mut record, f);
        wage.label(asked_wage_text(f, data));
        seen_cell(&mut seen, f);
        if row.clicked() {
            pick = Some(Pick::Show(contender));
        }
    }
    (pick, first)
}

/// The rival clubs' fighters in activity `filter` shows, the one `shown` selected,
/// those the week's `moves` are on in bronze, each club under its fighter's name;
/// returns the fighter or the club clicked.
pub(super) fn rival_list(
    ui: &mut egui::Ui,
    state: &GameState,
    (moves, shown): (&[Move], Option<Contender>),
    ((filter, search), sort): ((MarketFilter, &str), &mut MarketSort),
    data: &DesignData,
) -> (Option<Pick>, Option<Contender>) {
    let titles = [
        (tr!("roster-age"), Some(SortBy::Age)),
        (tr!("market-col-fame"), Some(SortBy::Fame)),
        (tr!("record-title"), Some(SortBy::Wins)),
        (tr!("market-col-value"), Some(SortBy::Value)),
        (tr!("market-col-wage"), Some(SortBy::Wage)),
        (tr!("market-seen"), None),
    ];
    let active = (state.rivals.iter().enumerate())
        .flat_map(|(club, r)| {
            let fighters = r.fighters.iter().enumerate();
            fighters.map(move |(fighter, f)| (RivalId { club, fighter }, f))
        })
        .filter(|(_, f)| f.status == Status::Active);
    let total = active.clone().count();
    let mut rows: Vec<_> = active
        .filter(|(id, f)| {
            let club = club_name(id.club, state);
            filter.shows(f) && searched(search, &[&stage_name(&f.name), &club])
        })
        .collect();
    sort.apply(&mut rows, |(_, f)| f, data);
    list_count(ui, rows.len(), Some(total));
    list_header(ui, RIVAL_COLUMNS, titles, sort);
    ui.spacing_mut().item_spacing.y = 0.0;
    let first = rows.first().map(|&(id, _)| Contender::Rival(id));
    let mut pick = None;
    for (n, (id, f)) in rows.into_iter().enumerate() {
        let contender = Contender::Rival(id);
        let marks = (n % 2 == 1, shown == Some(contender));
        let (row, mut name, [mut age, mut fame, mut record, mut value, mut wage, mut seen]) =
            list_row(ui, RIVAL_COLUMNS, marks, (egui::Sense::click(), ROW_HEIGHT));
        if !ui.is_rect_visible(row.rect) {
            continue;
        }
        let (shown_name, class) = ranked_name(contender, state, data);
        name_lines(
            &mut name,
            f,
            (shown_name, picked(moves, Target::Rival(id))),
            |ui| {
                ui.label(egui::RichText::new(format!("{class} · ")).small().weak());
                let club = egui::RichText::new(club_name(id.club, state)).small();
                if ui.link(club).clicked() {
                    pick = Some(Pick::Club(id.club));
                }
            },
        );
        age_fame_cells(&mut age, &mut fame, f);
        record_cell(&mut record, f);
        value.colored_label(LIGHT_BRONZE, tr!("estimate", value = estimate(f, data)));
        wage.label(asked_wage_text(f, data));
        seen_cell(&mut seen, f);
        if row.clicked() && pick.is_none() {
            pick = Some(Pick::Show(contender));
        }
    }
    (pick, first)
}

/// The club's fighters in activity, the one `shown` selected, each with its contract
/// and whether it is for sale; returns the one clicked.
pub(super) fn sale_list(
    ui: &mut egui::Ui,
    state: &GameState,
    shown: Option<Contender>,
    data: &DesignData,
) -> (Option<Pick>, Option<Contender>) {
    let mut sort = MarketSort::default();
    let titles = [
        (tr!("roster-age"), None),
        (tr!("market-col-fame"), None),
        (tr!("record-title"), None),
        (tr!("market-contract"), None),
        (tr!("market-sale-status"), None),
    ];
    let active = (state.fighters.iter().enumerate()).filter(|(_, f)| f.status == Status::Active);
    list_count(ui, active.clone().count(), None);
    list_header(ui, SALE_COLUMNS, titles, &mut sort);
    ui.spacing_mut().item_spacing.y = 0.0;
    let season = state.date(data).season;
    let mut pick = None;
    let first = active.clone().next().map(|(i, _)| Contender::Club(i));
    for (n, (i, f)) in active.enumerate() {
        let contender = Contender::Club(i);
        let marks = (n % 2 == 1, shown == Some(contender));
        let (row, mut name, [mut age, mut fame, mut record, mut contract, mut sale]) =
            list_row(ui, SALE_COLUMNS, marks, (egui::Sense::click(), ROW_HEIGHT));
        if !ui.is_rect_visible(row.rect) {
            continue;
        }
        let (shown_name, class) = ranked_name(contender, state, data);
        name_lines(&mut name, f, (shown_name, false), |ui| {
            ui.label(egui::RichText::new(class).small().weak());
        });
        age_fame_cells(&mut age, &mut fame, f);
        record_cell(&mut record, f);
        contract_cell(&mut contract, f, season);
        sale_status_cell(
            &mut sale,
            i,
            unsellable_text(f, state, data).as_deref(),
            state,
        );
        if row.clicked() {
            pick = Some(Pick::Show(contender));
        }
    }
    (pick, first)
}

/// A fighter's contract, in blood in its last season.
pub(super) fn contract_cell(ui: &mut egui::Ui, f: &CareerFighter, season: u64) {
    match f.contract {
        Some(c) if c.ends <= season => {
            let text = tr!("contract-last-season", wage = c.wage, bonus = c.win_bonus);
            ui.colored_label(theme::BLOOD, text)
        }
        Some(c) => ui.label(tr!(
            "contract-until",
            wage = c.wage,
            bonus = c.win_bonus,
            season = c.ends
        )),
        None => ui.label(""),
    };
}

/// Whether the club's fighter `i` is listed, kept or not for sale.
pub(super) fn sale_status_cell(
    ui: &mut egui::Ui,
    i: usize,
    unsellable: Option<&str>,
    state: &GameState,
) {
    if state.transfer_list.contains(&i) {
        chip(ui, Icon::Listed, tr!("market-listed"));
    } else if state.kept.contains(&i) {
        chip(ui, Icon::Kept, tr!("keep"));
    } else if let Some(text) = unsellable {
        chip(ui, Icon::Recent, text);
    } else {
        ui.label("");
    }
}

/// The moves on the club's fighter `i`, and the offer refused if any.
pub(super) fn sale_actions(
    ui: &mut egui::Ui,
    (i, f): (usize, &CareerFighter),
    sellable: bool,
    state: &GameState,
    moves: &mut Vec<Move>,
    data: &DesignData,
) -> Option<Pick> {
    let mut pick = None;
    if state.transfer_list.contains(&i) {
        toggle(ui, moves, Move::Unlist(i), &tr!("unlist"), true);
    } else if state.kept.contains(&i) {
        toggle(ui, moves, Move::Unkeep(i), &tr!("unkeep"), true);
    } else if sellable {
        let keep = Move::Keep(i);
        toggle(ui, moves, keep, &tr!("keep"), state.may_move(keep, data));
        let list = Move::List(i);
        toggle(ui, moves, list, &tr!("list"), state.may_move(list, data));
    }
    for offer in state.sale_offers.iter().filter(|o| o.fighter == i) {
        let accept = Move::AcceptOffer {
            fighter: i,
            rival: offer.rival,
        };
        let label = tr!(
            "accept-offer",
            club = club_name(offer.rival, state),
            price = offer.price
        );
        toggle(ui, moves, accept, &label, state.may_move(accept, data));
        if ui.button(tr!("refuse-offer")).clicked() {
            pick = Some(Pick::Refuse(*offer));
        }
    }
    let asked = GameState::asked_terms(f, data);
    let renew = Move::Renew(i, asked);
    if state.may_move(renew, data) {
        let label = tr!("renew", wage = asked.wage);
        if let Some(m) = terms_button(ui, moves, renew, &label, true) {
            pick = Some(Pick::Terms(m));
        }
    }
    toggle(ui, moves, Move::Release(i), &tr!("release"), true);
    pick
}
