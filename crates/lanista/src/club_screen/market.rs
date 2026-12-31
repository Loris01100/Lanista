//! The market view and the sheet of a fighter out of the club.

use lanista_core::colosseum::Contender;
use lanista_core::design_data::DesignData;
use lanista_core::fighter::ClassId;
use lanista_core::fighter::career::{CareerFighter, Status};
use lanista_core::market::{Move, SaleOffer, Target, value};
use lanista_core::rivals::RivalId;
use lanista_core::state::GameState;
use reesch::egui;

use super::colosseums::arrow;
use super::{ClubScreen, View, chip};
use crate::lang::tr;
use crate::texts::{
    class_key_name, club_name, move_text, rival_fighter_name, stage_name, unsellable_text, weeks,
};
use crate::theme::{self, Icon};

mod cards;
mod lists;
mod outside;
mod terms;
use cards::{club_card, pick_hint, plaque};
use lists::{
    contract_cell, free_agent_list, header_text, rival_list, sale_actions, sale_list,
    sale_status_cell,
};

/// Which fighters out of the club the market lists, kept while the game runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MarketFilter {
    /// The youngest and oldest ages shown.
    age: (u32, u32),
    /// The least fame shown.
    fame: u32,
    /// The fewest wins shown.
    wins: u32,
    /// The least share of fights won shown, in percent.
    win_rate: u32,
    /// The only class shown, if one is chosen.
    pub(super) class: Option<ClassId>,
    /// Whether only the fighters observed at least once are shown.
    pub(super) seen: bool,
}

impl Default for MarketFilter {
    fn default() -> Self {
        Self {
            age: (0, 99),
            fame: 0,
            wins: 0,
            win_rate: 0,
            class: None,
            seen: false,
        }
    }
}

impl MarketFilter {
    #[cfg(test)]
    pub(super) fn new(age: (u32, u32), fame: u32, wins: u32, win_rate: u32) -> Self {
        Self {
            age,
            fame,
            wins,
            win_rate,
            ..Self::default()
        }
    }

    /// Whether the market lists `fighter`.
    pub(super) fn shows(&self, fighter: &CareerFighter) -> bool {
        let r = fighter.record;
        let fights = r.wins + r.losses + r.draws;
        let rate = (r.wins * 100).checked_div(fights).unwrap_or(0);
        (self.age.0..=self.age.1).contains(&fighter.age)
            && fighter.fame.value() >= self.fame
            && r.wins >= self.wins
            && rate >= self.win_rate
            && self.class.is_none_or(|c| c == fighter.class)
            && (!self.seen || fighter.observed_weeks > 0)
    }

    /// The filters, one under the other, each under its name: class, age, fame, wins,
    /// share of wins, then whether only the fighters observed are shown.
    fn column(&mut self, ui: &mut egui::Ui, data: &DesignData) {
        ui.label(tr!("filter-class"));
        let name = |c: Option<ClassId>| {
            c.and_then(|c| data.class(c))
                .map_or_else(|| tr!("filter-every-class"), |c| class_key_name(&c.key))
        };
        egui::ComboBox::from_id_salt("market class")
            .width(ui.available_width())
            .selected_text(name(self.class))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.class, None, name(None));
                for c in (0..).zip(&data.classes).map(|(i, _)| Some(ClassId(i))) {
                    ui.selectable_value(&mut self.class, c, name(c));
                }
            });
        ui.add_space(4.0);
        ui.label(tr!("filter-age"));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut self.age.0).range(0..=self.age.1));
            ui.label(tr!("filter-to"));
            ui.add(egui::DragValue::new(&mut self.age.1).range(self.age.0..=99));
        });
        ui.add_space(4.0);
        ui.spacing_mut().slider_width = ui.available_width();
        ui.label(format!("{} · {}", tr!("filter-fame"), self.fame));
        ui.add(egui::Slider::new(&mut self.fame, 0..=100).show_value(false));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(tr!("filter-wins"));
            ui.add(egui::DragValue::new(&mut self.wins).range(0..=999));
        });
        ui.add_space(4.0);
        ui.label(format!("{} · {} %", tr!("filter-win-rate"), self.win_rate));
        ui.add(egui::Slider::new(&mut self.win_rate, 0..=100).show_value(false));
        ui.add_space(4.0);
        ui.checkbox(&mut self.seen, tr!("filter-seen"));
    }
}

/// A column the market's lists sort by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SortBy {
    Age,
    Fame,
    Wins,
    Value,
    Wage,
}

impl SortBy {
    fn key(self, fighter: &CareerFighter, data: &DesignData) -> u32 {
        let economy = &data.economy;
        match self {
            Self::Age => fighter.age,
            Self::Fame => fighter.fame.value(),
            Self::Wins => fighter.record.wins,
            Self::Value => value(fighter, &economy.market),
            Self::Wage => economy.contracts.asked_wage(fighter, &economy.market),
        }
    }
}

/// How the market's lists are sorted, kept while the game runs: by the column whose
/// title was clicked, highest first, lowest first after a second click; none keeps
/// their order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct MarketSort {
    by: Option<SortBy>,
    ascending: bool,
}

impl MarketSort {
    #[cfg(test)]
    pub(super) fn new(by: SortBy, ascending: bool) -> Self {
        Self {
            by: Some(by),
            ascending,
        }
    }

    /// Sorts `rows`, `fighter` giving each one's fighter.
    pub(super) fn apply<T>(
        self,
        rows: &mut [T],
        fighter: impl Fn(&T) -> &CareerFighter,
        data: &DesignData,
    ) {
        let Some(by) = self.by else { return };
        rows.sort_by(|a, b| {
            let order = by.key(fighter(a), data).cmp(&by.key(fighter(b), data));
            if self.ascending {
                order
            } else {
                order.reverse()
            }
        });
    }

    /// A column's title, clicked to sort by it, with an arrow when the lists are.
    fn title(&mut self, ui: &mut egui::Ui, title: &str, by: SortBy) {
        ui.horizontal(|ui| {
            let label = egui::Label::new(header_text(title)).sense(egui::Sense::click());
            let mut clicked = ui
                .add(label)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked();
            if self.by == Some(by) {
                let dir = if self.ascending {
                    egui::Vec2::UP
                } else {
                    egui::Vec2::DOWN
                };
                clicked |= arrow(ui, dir, theme::BRONZE).clicked();
            }
            if clicked {
                self.ascending = self.by == Some(by) && !self.ascending;
                self.by = Some(by);
            }
        });
    }
}

/// What a click on the market asks for.
enum Pick {
    /// Show this fighter in the market's card.
    Show(Contender),
    /// Open the sheet of this fighter.
    Open(Target),
    /// Open the sheet of the club's fighter.
    Sheet(usize),
    /// Write an offer for this rival fighter, starting from this price.
    Negotiate(RivalId, u32),
    /// Open the page of this rival club.
    Club(usize),
    /// Turn down this rival club's offer for one of the club's fighters.
    Refuse(SaleOffer),
    /// Negotiate this signing or renewal.
    Terms(Move),
}

impl ClubScreen {
    /// The market, in three columns over this week's moves: on the left the roster's
    /// room, the tabs, the search and the filters; in the middle the free agents, the
    /// rival fighters or the club's fighters, a fighter out of the club only if it passes
    /// the search and the filters; on the right the card of the fighter whose row was
    /// clicked, the list's first until one is.
    pub(super) fn market(&mut self, ui: &mut egui::Ui) {
        dense(ui.style_mut());
        let panel = |fill| {
            egui::Frame::new()
                .fill(fill)
                .inner_margin(egui::Margin::symmetric(18, 16))
        };
        let bar = egui::Frame::new()
            .fill(theme::INK)
            .stroke(egui::Stroke::new(1.0_f32, theme::WOOD_LIGHTER))
            .inner_margin(egui::Margin::symmetric(18, 8));
        egui::TopBottomPanel::bottom("market week")
            .frame(bar)
            .show_inside(ui, |ui| self.week_moves(ui));
        egui::SidePanel::left("market tabs")
            .resizable(false)
            .exact_width(SIDE_WIDTH)
            .frame(panel(theme::WOOD))
            .show_inside(ui, |ui| self.market_side(ui));
        let mut pick = None;
        egui::SidePanel::right("market card")
            .resizable(false)
            .exact_width(CARD_WIDTH)
            .frame(panel(theme::WOOD))
            .show_inside(ui, |ui| pick = self.market_card(ui));
        let list = egui::Frame::new().inner_margin(egui::Margin {
            left: 18,
            right: 14,
            top: 14,
            bottom: 0,
        });
        let mut first = None;
        egui::CentralPanel::default()
            .frame(list)
            .show_inside(ui, |ui| {
                let filter = (self.market_filter, self.market_search.as_str());
                let sort = &mut self.market_sort;
                let (data, state) = (&self.data, &self.state);
                let listed = (&self.decisions.moves[..], self.market_shown);
                let tab = self.market_tab;
                let list =
                    egui::ScrollArea::vertical()
                        .auto_shrink(false)
                        .show(ui, |ui| match tab {
                            MarketTab::FreeAgents => {
                                free_agent_list(ui, state, listed, (filter, sort), data)
                            }
                            MarketTab::Rivals => {
                                rival_list(ui, state, listed, (filter, sort), data)
                            }
                            MarketTab::Yours => sale_list(ui, state, listed.1, data),
                        });
                let (picked, top) = list.inner;
                pick = pick.take().or(picked);
                first = top;
            });
        if self
            .market_shown
            .is_none_or(|c| tab_of(c) != self.market_tab)
        {
            self.market_shown = first;
        }
        match pick {
            Some(Pick::Show(shown)) => self.market_shown = Some(shown),
            Some(Pick::Open(target)) => self.go_to(View::Outside(target)),
            Some(Pick::Sheet(i)) => self.go_to(View::Sheet(i)),
            Some(Pick::Negotiate(id, price)) => self.offer_draft = Some((id, price)),
            Some(Pick::Club(club)) => self.go_to(View::Rival(club)),
            Some(Pick::Terms(m)) => self.terms_draft = Some(m),
            Some(Pick::Refuse(offer)) => {
                let accept = Move::AcceptOffer {
                    fighter: offer.fighter,
                    rival: offer.rival,
                };
                self.decisions.moves.retain(|m| *m != accept);
                self.state.sale_offers.retain(|o| *o != offer);
            }
            None => {}
        }
    }

    /// The bar under the market: this week's moves, each in its plaque to cancel, the
    /// price a rival club asked for its fighter and the offer being written; the
    /// market's rules on its title.
    fn week_moves(&mut self, ui: &mut egui::Ui) {
        let data = &self.data;
        let state = &self.state;
        let moves = &mut self.decisions.moves;
        let mut close = false;
        let mut cancel = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let title = display(ui, tr!("market-this-week"), 17.0);
            ui.label(title.color(theme::BRONZE))
                .on_hover_text(tr!("market-rules"));
            if moves.is_empty() && state.counter_offer.is_none() && self.offer_draft.is_none() {
                ui.label(egui::RichText::new(tr!("market-no-move")).weak());
            }
            if let Some((id, price)) = state.counter_offer {
                plaque(ui, |ui| {
                    ui.label(tr!(
                        "market-counter-offer",
                        club = club_name(id.club, state),
                        price = price,
                        fighter = rival_fighter_name(id, state, data)
                    ));
                    if ui.small_button(tr!("market-offer-this-price")).clicked() {
                        set_offer(moves, id, price);
                    }
                });
            }
            if let Some((id, price)) = &mut self.offer_draft {
                plaque(ui, |ui| {
                    ui.label(tr!(
                        "market-offer-for",
                        fighter = rival_fighter_name(*id, state, data)
                    ));
                    ui.add(egui::DragValue::new(price).speed(5));
                    let allowed = state.may_move(Move::Offer(*id, *price), data);
                    let make = egui::Button::new(tr!("market-make-offer"));
                    if ui.add_enabled(allowed, make).clicked() {
                        set_offer(moves, *id, *price);
                        close = true;
                    }
                    close |= ui.small_button(tr!("cancel")).clicked();
                    if let Some(text) = state
                        .rival_fighter(*id)
                        .and_then(|f| unsellable_text(f, state, data))
                    {
                        ui.colored_label(theme::BLOOD, text);
                    }
                    let standing = state.standing(id.club, data);
                    if !data.world.relations.standings.get(standing).deals {
                        let refuses = tr!("market-rival-refuses", club = club_name(id.club, state));
                        ui.colored_label(theme::BLOOD, refuses);
                    }
                });
            }
            for (n, &m) in moves.iter().enumerate() {
                plaque(ui, |ui| {
                    ui.label(move_text(m, state, data));
                    let button = egui::Button::new(egui::RichText::new("×").weak()).frame(false);
                    if ui.add(button).on_hover_text(tr!("cancel")).clicked() {
                        cancel = Some(n);
                    }
                });
            }
        });
        if close {
            self.offer_draft = None;
        }
        if let Some(n) = cancel {
            self.decisions.moves.remove(n);
        }
    }

    /// The market's left column: the roster's room, the tabs with how many each lists,
    /// the search and the filters but on the club's own tab, then the button clearing
    /// them at the bottom.
    fn market_side(&mut self, ui: &mut egui::Ui) {
        let active = self.state.active_fighters();
        let max = self.data.economy.max_fighters;
        let free = u32::try_from(active).map_or(0, |a| max.saturating_sub(a));
        ui.heading(tr!("view-market"));
        let room = tr!("market-roster", active = active, max = max, free = free);
        if free == 0 {
            chip(ui, Icon::Full, room);
        } else {
            ui.label(egui::RichText::new(room).weak());
        }
        ui.add_space(14.0);
        let search = self.market_search.as_str();
        let [free, rivals, yours] = market_counts(&self.state, (self.market_filter, search));
        for (tab, text, count) in [
            (MarketTab::FreeAgents, tr!("market-tab-free"), free),
            (MarketTab::Rivals, tr!("market-tab-rivals"), rivals),
            (MarketTab::Yours, tr!("market-tab-yours"), yours),
        ] {
            if market_tab(ui, text, count, self.market_tab == tab) {
                self.market_tab = tab;
            }
        }
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        let filters = self.market_tab != MarketTab::Yours;
        if filters {
            ui.label(tr!("market-search"));
            let field = egui::TextEdit::singleline(&mut self.market_search)
                .hint_text(tr!("market-search-hint"))
                .desired_width(f32::INFINITY);
            ui.add(field);
            ui.add_space(4.0);
            self.market_filter.column(ui, &self.data);
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                let default = MarketFilter::default();
                let clear = egui::Button::new(tr!("filter-clear"))
                    .min_size(egui::vec2(ui.available_width(), 32.0));
                let cleared = self.market_filter == default && self.market_search.is_empty();
                if ui.add_enabled(!cleared, clear).clicked() {
                    self.market_filter = default;
                    self.market_search.clear();
                }
            });
        }
    }

    /// The market's right column: the card of the fighter picked in the list shown, or
    /// a word to pick one; returns what was clicked.
    fn market_card(&mut self, ui: &mut egui::Ui) -> Option<Pick> {
        let shown = self.market_shown.filter(|&c| tab_of(c) == self.market_tab);
        let target = match shown {
            Some(Contender::FreeAgent(a)) => Target::FreeAgent(a),
            Some(Contender::Rival(id)) => Target::Rival(id),
            Some(Contender::Club(i)) => {
                let moves = &mut self.decisions.moves;
                return club_card(ui, i, &self.state, moves, &self.data);
            }
            None => {
                pick_hint(ui);
                return None;
            }
        };
        let mut moves = std::mem::take(&mut self.decisions.moves);
        let mut compared = self.compared;
        let pick = self.outside_card(ui, target, &mut moves, &mut compared);
        self.decisions.moves = moves;
        self.compared = compared;
        pick
    }
}

/// "Observé 2 semaines" or "Jamais observé".
pub(super) fn observed_text(fighter: &CareerFighter) -> String {
    match fighter.observed_weeks {
        0 => tr!("never-observed"),
        n => tr!("observed", weeks = weeks(n)),
    }
}

/// The value the market shows of a rival fighter.
// ponytail: the value rounded, until the recruiter estimates it.
pub(super) fn estimate(fighter: &CareerFighter, data: &DesignData) -> u32 {
    value(fighter, &data.economy.market) / 10 * 10
}

/// The weekly wage `fighter` would ask to join the club.
fn asked_wage_text(fighter: &CareerFighter, data: &DesignData) -> String {
    let economy = &data.economy;
    let wage = economy.contracts.asked_wage(fighter, &economy.market);
    tr!("wage", wage = wage)
}

/// Replaces the week's offer with one of `price` for rival fighter `id`.
fn set_offer(moves: &mut Vec<Move>, id: RivalId, price: u32) {
    moves.retain(|m| !matches!(m, Move::Offer(..)));
    moves.push(Move::Offer(id, price));
}

/// A button adding `m` to the week's moves, or taking it out when chosen already; only a
/// chosen one may be clicked when not `enabled`. An observation replaces another.
fn toggle(
    ui: &mut egui::Ui,
    moves: &mut Vec<Move>,
    m: Move,
    label: &str,
    enabled: bool,
) -> egui::Response {
    let chosen = moves.contains(&m);
    let button = egui::SelectableLabel::new(chosen, label);
    let response = ui.add_enabled(enabled || chosen, button);
    if response.clicked() {
        flip(moves, m);
    }
    response
}

/// Adds `m` to the week's moves, or takes it out when chosen already. An observation
/// replaces another.
fn flip(moves: &mut Vec<Move>, m: Move) {
    if moves.contains(&m) {
        moves.retain(|&other| other != m);
    } else {
        if matches!(m, Move::Observe(_)) {
            moves.retain(|other| !matches!(other, Move::Observe(_)));
        }
        moves.push(m);
    }
}

/// Whether `a` and `b` sign or renew the same fighter, whatever the terms.
fn same_fighter(a: Move, b: Move) -> bool {
    match (a, b) {
        (Move::Sign(a, _), Move::Sign(b, _)) | (Move::Renew(a, _), Move::Renew(b, _)) => a == b,
        _ => false,
    }
}

/// A button opening the negotiation of `m`, a signing or a renewal on the fighter's
/// asked terms, or of the one chosen already, shown selected; returns the move to
/// negotiate. Only a chosen one may be clicked when not `enabled`.
fn terms_button(
    ui: &mut egui::Ui,
    moves: &[Move],
    m: Move,
    label: &str,
    enabled: bool,
) -> Option<Move> {
    let chosen = moves.iter().copied().find(|&other| same_fighter(other, m));
    let button = egui::SelectableLabel::new(chosen.is_some(), label);
    let clicked = ui
        .add_enabled(enabled || chosen.is_some(), button)
        .clicked();
    clicked.then_some(chosen.unwrap_or(m))
}

fn observe_label(fighter: &CareerFighter) -> String {
    match fighter.observed_weeks {
        0 => tr!("observe"),
        weeks => tr!("observe-again", weeks = weeks),
    }
}

/// The market's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MarketTab {
    FreeAgents,
    Rivals,
    Yours,
}

/// The tab of the market a fighter is listed on.
fn tab_of(contender: Contender) -> MarketTab {
    match contender {
        Contender::FreeAgent(_) => MarketTab::FreeAgents,
        Contender::Rival(_) => MarketTab::Rivals,
        Contender::Club(_) => MarketTab::Yours,
    }
}

/// Whether `search` is empty or found, whatever the case, in one of `texts`.
fn searched(search: &str, texts: &[&str]) -> bool {
    let search = search.trim().to_lowercase();
    search.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(&search))
}

/// How many fighters each tab lists: the free agents and rival fighters the filter
/// and the search show, and the club's fighters in activity.
fn market_counts(state: &GameState, (filter, search): (MarketFilter, &str)) -> [usize; 3] {
    let listed = |f: &CareerFighter| f.status == Status::Active && filter.shows(f);
    let free = (state.free_agents.iter())
        .filter(|f| listed(f) && searched(search, &[&stage_name(&f.name)]))
        .count();
    let rivals = (0..state.rivals.len())
        .flat_map(|club| {
            let name = club_name(club, state);
            (state.rivals[club].fighters.iter())
                .filter(move |f| listed(f) && searched(search, &[&stage_name(&f.name), &name]))
        })
        .count();
    [free, rivals, state.active_fighters()]
}

/// One of the market's tabs, a full-width row with how many it lists on the right,
/// on a lighter wood when `shown`; whether it was clicked.
fn market_tab(ui: &mut egui::Ui, text: String, count: usize, shown: bool) -> bool {
    let size = egui::vec2(ui.available_width(), 36.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if shown {
        theme::WOOD_LIGHT
    } else if response.hovered() {
        ROW_HOVER
    } else {
        egui::Color32::TRANSPARENT
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, fill);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let inner = rect.shrink2(egui::vec2(10.0, 0.0));
    let left = egui::Align2::LEFT_CENTER;
    painter.text(
        inner.left_center(),
        left,
        text,
        font.clone(),
        theme::PARCHMENT,
    );
    let color = if shown {
        LIGHT_BRONZE
    } else {
        ui.visuals().weak_text_color()
    };
    let right = egui::Align2::RIGHT_CENTER;
    painter.text(inner.right_center(), right, count.to_string(), font, color);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// `text` in the display font at `size`.
fn display(ui: &egui::Ui, text: String, size: f32) -> egui::RichText {
    let mut font = egui::TextStyle::Heading.resolve(ui.style());
    font.size = size;
    egui::RichText::new(text).font(font)
}

/// Width of the market's left column.
const SIDE_WIDTH: f32 = 236.0;

/// Width of the market's card.
const CARD_WIDTH: f32 = 410.0;

/// Width of the bar under a record in the lists.
const RECORD_BAR_WIDTH: f32 = 132.0;

/// Size of a record's figures in the lists, between the small print and the body.
const RECORD_TEXT_SIZE: f32 = 13.0;

/// A record's wins in figures, lighter than the bar's to read on wood.
const LIGHT_LAUREL: egui::Color32 = egui::Color32::from_rgb(0x9D, 0xBA, 0x62);

/// A record's losses in figures, lighter than the bar's to read on wood.
const LIGHT_BLOOD: egui::Color32 = egui::Color32::from_rgb(0xE0, 0x67, 0x5C);

/// Width of a stat's name on the card.
const BAND_LABEL_WIDTH: f32 = 44.0;

/// Width of a stat's range in figures on the card.
const BAND_TEXT_WIDTH: f32 = 60.0;

/// The band of a range on the card: a darker bronze, under the pale mark.
const BAND_FILL: egui::Color32 = egui::Color32::from_rgb(0x8C, 0x6A, 0x33);

/// Height of a row of the market's lists: a name over its class.
const ROW_HEIGHT: f32 = 42.0;

/// Height of the titles' row of the market's lists.
const HEADER_HEIGHT: f32 = 26.0;

/// Shrinks the text and the widgets of the market to the mockup's sizes, smaller
/// than the other screens' so that its list, filters and card hold more.
fn dense(style: &mut egui::Style) {
    for (text, size) in [
        (egui::TextStyle::Small, 12.0),
        (egui::TextStyle::Body, 15.0),
        (egui::TextStyle::Button, 15.0),
    ] {
        if let Some(font) = style.text_styles.get_mut(&text) {
            font.size = size;
        }
    }
    style.spacing.interact_size.y = 26.0;
    style.spacing.item_spacing.y = 6.0;
    style.spacing.button_padding.y = 4.0;
}

/// Every other row of the market's lists.
const ROW_STRIPE: egui::Color32 = egui::Color32::from_rgb(0x29, 0x22, 0x1C);

/// A row of the market's lists or a tab under the pointer.
const ROW_HOVER: egui::Color32 = egui::Color32::from_rgb(0x3A, 0x2F, 0x26);

/// The figures that stand out on the market: values, weeks observed, counts.
const LIGHT_BRONZE: egui::Color32 = egui::Color32::from_rgb(0xE4, 0xB8, 0x67);

/// Room between two columns of the market's lists.
const COLUMN_GAP: f32 = 10.0;

/// Room at each end of a row of the market's lists.
const ROW_PADDING: f32 = 8.0;

/// The least width of the names' column, its picture included, however narrow the window.
const NAME_MIN_WIDTH: f32 = 198.0;

/// The most width of the names' column: past it, the other columns share the room.
const NAME_MAX_WIDTH: f32 = 300.0;
