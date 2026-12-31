//! The player's club, week after week: the general menu and its calendar, the fighter
//! list, a fighter's sheet, the summary of the week's fights, the newspaper, the colosseums, the market and the
//! staff (in their own modules), with the sheet of a fighter out of the club and the page
//! of a rival club. Fights are watched in the combat screen; the same seed and decisions
//! give the same game as the `career` tool. The game is saved after every week, and when
//! the player asks.

mod alerts;
mod colosseums;
mod fighter_sheet;
mod fights;
mod ludus;
mod market;
mod paper;
mod roster;
mod staff;
mod week;
mod widgets;
mod wiki;
mod windows;
mod world_map;

use std::path::PathBuf;

use colosseums::{ContinentPart, contender_view, ranking_recap};
#[cfg(test)]
use market::SortBy;
use market::{MarketFilter, MarketSort, MarketTab};
use std::rc::Rc;
use wiki::Entry;

use lanista_core::calendar::{Date, SeasonPhase};
use lanista_core::colosseum::{ColosseumId, Contender, Continent};
use lanista_core::design_data::DesignData;
use lanista_core::economy::Flow;
use lanista_core::fighter::career::{Activity, FightSummary, Status};
use lanista_core::fighter::injury::{Injury, Side};
use lanista_core::journal::FightLine;
use lanista_core::market::{Move, Target};
use lanista_core::rivals::RivalId;
use lanista_core::staff::Role;
use lanista_core::state::{Decisions, GameState, next_week};
use macroquad::prelude::*;
use reesch::{Assets, Audio, Bindings, Screen, Transition, egui};

use crate::Action;
use crate::combat_screen::{CombatScreen, Watched};
use crate::debug;
use crate::lang::tr;
use crate::options;
use crate::portrait::Portraits;
use crate::saves;
use crate::texts::{
    Article, activity_name, club_name, continent_in, fight_text, fighter_name, ludus_move_text,
    market_news_text, money_line, move_text, named_club, priced, rival_fighter_name, school_name,
    staff_move_text, staff_news_text, title_article, title_changed, titles_text, wealth_name,
    wealth_text, week_lines, year_text,
};
use crate::theme::{self};
use crate::title_screen::{Slot, read_slots};

pub(crate) use fighter_sheet::sheet;
use fighter_sheet::{
    SHEET_WIDE, best_stats, full_portrait, history, neighbours, profile, record_chips,
    sheet_header, three_columns,
};
use fights::{face_row, fight_card, half_bar, injury_icon, to_watch};
use week::{Likely, SheetWeek, WeekKind, exception, here, ordered, settle_plan, week_panel};
pub(crate) use widgets::gauge;
use widgets::{
    TABS_RESERVE, arrow_link, chip, fraction, meter_sized, phase_color, phase_key, section,
    side_by_side, tabs_width, week_cell, wrapped_chip,
};

const BACKGROUND: Color = Color::new(0.16, 0.13, 0.11, 1.0);
/// Ranks shown in a colosseum's ranking; the others are unranked.
const RANKS_SHOWN: usize = 50;
/// Width of the game's window, as the options'.
const GAME_WIDTH: f32 = 420.0;
/// Widest a page of the newspaper gets, margins included.
const PAPER_WIDTH: f32 = 960.0;
/// Width from which the newspaper sets its last issue in two columns.
const PAPER_COLUMNS_FROM: f32 = 720.0;
/// The phases of a season, in order, as the calendar's legend shows them.
const PHASES: [SeasonPhase; 3] = [
    SeasonPhase::Competition,
    SeasonPhase::GreatEvent,
    SeasonPhase::OffSeason,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    /// The general menu: the season's calendar, alerts, the last week's paper.
    Menu,
    /// The fighter list, each fighter's week decided in one click.
    Roster,
    /// The sheet of the fighter at this index of the club.
    Sheet(usize),
    /// The summary of last week's fights.
    Fights,
    /// The newspaper, the Acta Diurna, one issue at a time.
    Paper,
    /// One continent's colosseums (arena, prestige, purses, champion and ranking) or
    /// its rival clubs.
    Colosseums,
    /// Free agents, rival fighters for sale, and the club's fighters to sell or release.
    Market,
    /// The trainer, the doctor and the recruiter, hired and dismissed.
    Staff,
    /// The club's plots and their buildings, named after its culture.
    Ludus,
    /// What the club sees of a free agent or a rival club's fighter.
    Outside(Target),
    /// The rival club at this index: profile, money, titles and fighters.
    Rival(usize),
    /// The game's encyclopedia, open on this page.
    Wiki(Entry),
    /// The world's colosseums where they stand, and the club's fighters sent to them.
    Map,
}

/// One of the club's fights, as the fight summary shows it.
#[derive(Debug, Clone, PartialEq)]
struct FightReport {
    /// Index of the club's fighter.
    fighter: usize,
    colosseum: ColosseumId,
    /// Whether the colosseum's title was at stake.
    title: bool,
    fight: FightSummary,
    /// The fight as the journal tells it.
    line: FightLine,
    /// Entry fee, receipts and prize.
    money: i64,
    /// Form before and after the week.
    form: (u32, u32),
    injury: Option<Injury>,
}

pub struct ClubScreen {
    data: Rc<DesignData>,
    state: GameState,
    /// This week's decisions, the suggested ones until the player changes them.
    decisions: Decisions,
    view: View,
    /// The views opened before the current one, the last the first « Retour » comes
    /// back to.
    history: Vec<View>,
    /// The views « Retour » left, the last the first « Suivant » opens again.
    forward: Vec<View>,
    /// Each fighter's weeks, newest first, in club order.
    histories: Vec<Vec<(u64, Vec<String>)>>,
    /// The last week played: its number, the money line, then one line per fighter.
    last_week: Option<(u64, Vec<String>)>,
    /// The last week's title fights and titles changing hands, each told whether the
    /// title changed hands.
    week_titles: Vec<(bool, Article)>,
    /// The last week's fights.
    fights: Vec<FightReport>,
    /// Fights still to watch, the next one last, each with those who survive a fatal
    /// blow in it.
    to_watch: Vec<Watched>,
    /// Folder of the save files; `None` saves nothing.
    saves: Option<PathBuf>,
    /// The outcome of the last save or load, for the player.
    message: Option<String>,
    /// What each of `saves::SLOTS` holds.
    slots: [Slot; saves::SLOTS.len()],
    /// The slot waiting for the player to confirm saving over it.
    confirm: Option<usize>,
    /// The offer being written on the market: the rival fighter and the price.
    offer_draft: Option<(RivalId, u32)>,
    /// The signing or renewal being negotiated, in its window, with the terms offered.
    terms_draft: Option<Move>,
    /// The club's fighter the sheet of a fighter out of the club is compared with.
    compared: Option<usize>,
    /// The likely opponents of the club's fighter in its fight (`fight_preview`), for
    /// the week, the fighter and the activity they were found for.
    likely: Option<Likely>,
    /// Which fighters out of the club the market lists.
    market_filter: MarketFilter,
    /// How the market's lists are sorted.
    market_sort: MarketSort,
    /// The market's tab shown.
    market_tab: MarketTab,
    /// The fighter whose card the market shows, if it is in the tab shown.
    market_shown: Option<Contender>,
    /// The text the market's names and clubs are searched for.
    market_search: String,
    /// The post the staff view shows.
    shown_role: Role,
    /// The plot the ludus view shows; `None`, the club's starting one.
    shown_plot: Option<usize>,
    /// What the encyclopedia's search looks for; empty, the pages of the category shown.
    wiki_search: String,
    /// The week of the newspaper's issue shown; `None` shows the last one.
    shown_issue: Option<u64>,
    /// Whether the options are laid over the screen.
    options_open: bool,
    /// Whether the game's window (save slots, main menu) is laid over the screen.
    game_open: bool,
    /// The window laid over the screen in place of playing the week, if any.
    held: Option<Held>,
    /// The continent the colosseums view shows, the club's at first.
    shown_continent: Continent,
    /// The prestige of the colosseums the colosseums view shows; `None` shows them all.
    shown_prestige: Option<u32>,
    /// Whether the colosseums view shows the continent's colosseums or its rival clubs.
    shown_part: ContinentPart,
    /// The colosseum chosen on the world map, where the club's fighters may be sent.
    map_chosen: Option<ColosseumId>,
    bindings: Bindings<Action>,
    /// The fighters shown in the views.
    portraits: Portraits,
    /// Debug builds: the `data/` files reloaded when they change.
    data_watch: debug::DataWatch,
    /// Debug builds: the console opened by F2.
    console: debug::Console,
}

impl ClubScreen {
    /// The game `state`, saved in `saves`.
    pub fn new(
        data: Rc<DesignData>,
        state: GameState,
        saves: Option<PathBuf>,
        bindings: Bindings<Action>,
    ) -> Self {
        let mut screen = Self {
            decisions: state.suggested_decisions(&data),
            histories: vec![Vec::new(); state.fighters.len()],
            shown_continent: state.continent,
            shown_prestige: None,
            shown_part: ContinentPart::Colosseums,
            map_chosen: None,
            slots: read_slots(saves.as_deref(), &data),
            data,
            state,
            view: View::Menu,
            history: Vec::new(),
            forward: Vec::new(),
            last_week: None,
            week_titles: Vec::new(),
            fights: Vec::new(),
            to_watch: Vec::new(),
            saves,
            message: None,
            confirm: None,
            offer_draft: None,
            terms_draft: None,
            compared: None,
            likely: None,
            market_filter: MarketFilter::default(),
            market_sort: MarketSort::default(),
            market_tab: MarketTab::FreeAgents,
            market_shown: None,
            market_search: String::new(),
            shown_role: Role::Trainer,
            shown_plot: None,
            wiki_search: String::new(),
            shown_issue: None,
            options_open: false,
            game_open: false,
            held: None,
            bindings,
            portraits: Portraits::default(),
            data_watch: debug::DataWatch::default(),
            console: debug::Console::default(),
        };
        screen.read_journal();
        screen
    }

    /// Each fighter's weeks, the last week and its fights, as the game's journal
    /// keeps them: after a week, and when a game is loaded.
    fn read_journal(&mut self) {
        let data = &self.data;
        let journal = &self.state.journal;
        let fighters = &self.state.fighters;
        let dominant = |i: usize| fighters.get(i).map_or(Side::Right, |f| f.dominant_hand);
        self.histories = (0..fighters.len().max(journal.fighters.len()))
            .map(|i| {
                // Newest first, as the sheet shows them.
                let weeks = journal.fighters.get(i).into_iter().flatten().rev();
                weeks
                    .map(|w| (w.week, week_lines(w, dominant(i), data)))
                    .collect()
            })
            .collect();
        self.fights.clear();
        self.week_titles.clear();
        let Some(played) = &journal.last else {
            self.last_week = None;
            return;
        };
        let summary = &played.summary;
        let mut overview = vec![money_line(played.money.0, played.money.1, &summary.ledger)];
        if let Some(wealth) = summary.wealth {
            overview.push(tr!("club-becomes", wealth = wealth_name(wealth)));
        }
        overview.extend(summary.staff.iter().map(|&m| staff_news_text(m)));
        overview.extend(
            summary
                .market
                .iter()
                .map(|&news| market_news_text(news, &self.state, data)),
        );
        for (i, report) in summary.reports.iter().enumerate() {
            let (Some(report), Some(fighter)) = (report, fighters.get(i)) else {
                continue;
            };
            let entry = journal.fighters.get(i).and_then(|weeks| weeks.last());
            let Some(entry) = entry.filter(|e| e.week == played.week) else {
                continue;
            };
            let mut line = tr!(
                "labelled",
                label = fighter_name(i, fighter, data),
                text = activity_name(entry.activity, data)
            );
            if let Some(fight) = &entry.fight {
                line = format!("{line}, {}", fight_text(fight, data));
            }
            overview.push(line);
            if let (
                Some(fight),
                Some(line),
                Activity::Fight(colosseum)
                | Activity::TitleFight(colosseum)
                | Activity::Challenge(colosseum, _)
                | Activity::Melee(colosseum),
            ) = (&report.fight, &entry.fight, report.plan.activity)
            {
                let money = summary
                    .ledger
                    .iter()
                    .filter(|t| t.fighter == Some(i))
                    .filter(|t| {
                        matches!(
                            t.flow,
                            Flow::EntryFee | Flow::Receipts | Flow::WinPrize | Flow::ChampionBonus
                        )
                    })
                    .map(|t| t.amount)
                    .sum();
                self.fights.push(FightReport {
                    fighter: i,
                    colosseum,
                    title: matches!(report.plan.activity, Activity::TitleFight(_)),
                    fight: fight.clone(),
                    line: line.clone(),
                    money,
                    form: entry.form,
                    injury: report.new_injury,
                });
            }
        }
        let titles = summary.titles.iter().map(|&(c, news)| {
            let article = title_article(played.week, c, news, &self.state, data);
            (title_changed(news), article)
        });
        self.week_titles = titles.collect();
        // Titles changing hands first, the player's club first among each.
        self.week_titles
            .sort_by_key(|(changed, article)| (!changed, !article.ours));
        self.last_week = Some((played.week, overview));
    }

    #[cfg(test)]
    pub fn state(&self) -> &GameState {
        &self.state
    }

    #[cfg(test)]
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// Shows `message` to the player in the top bar.
    pub fn telling(mut self, message: String) -> Self {
        self.message = Some(message);
        self
    }

    /// Writes the game to `file`; tells the player only when asked or when it fails.
    fn save(&mut self, file: &str, asked: bool) {
        let Some(folder) = &self.saves else { return };
        match saves::write(folder, file, &self.state) {
            Ok(()) if asked => self.message = Some(tr!("save-saved")),
            Ok(()) => {}
            Err(e) => self.message = Some(tr!("save-failed", error = e.to_string())),
        }
    }

    /// Writes the game to the save slot `slot`.
    fn save_slot(&mut self, slot: usize) {
        self.confirm = None;
        self.save(saves::SLOTS[slot], true);
        self.slots = read_slots(self.saves.as_deref(), &self.data);
    }

    /// Saves to the slot `slot` at once when it is empty, else asks the player to
    /// confirm saving over the game it holds.
    fn ask(&mut self, slot: usize) {
        if self.slots[slot] == Slot::Empty {
            self.save_slot(slot);
        } else {
            self.confirm = Some(slot);
        }
    }

    /// Plays the week with the current decisions; its fights are queued to be
    /// watched, then summed up.
    fn next_week(&mut self) {
        // A fighter keeps fighting without what it refused, until the player says otherwise.
        let decisions = &mut self.decisions;
        for (plan, orders) in decisions.plans.iter().zip(&mut decisions.orders) {
            if plan.activity.fights() {
                orders.refused = plan.refused;
            }
        }
        next_week(&mut self.state, &self.decisions, &self.data);
        self.read_journal();
        self.shown_issue = None;
        self.to_watch = to_watch(&self.fights, &self.state, &self.data);
        let before = self.view;
        if !self.fights.is_empty() {
            self.go_to(View::Fights);
        }
        // Free agents are new each week: the one on screen or in the history may be gone
        // or replaced. A rival club's fighter sold or let go is followed.
        let free_agent = |v: &View| matches!(v, View::Outside(Target::FreeAgent(_)));
        for views in [&mut self.history, &mut self.forward] {
            views.retain(|v| !free_agent(v));
        }
        for i in 0..self.history.len() {
            self.history[i] = self.followed(self.history[i]);
        }
        for i in 0..self.forward.len() {
            self.forward[i] = self.followed(self.forward[i]);
        }
        self.history.dedup();
        self.forward.dedup();
        if free_agent(&before) && self.view == before {
            self.view = View::Market;
        }
        if matches!(self.market_shown, Some(Contender::FreeAgent(_))) {
            self.market_shown = None;
        }
        self.view = self.followed(self.view);
        self.decisions = self.state.suggested_decisions(&self.data);
        // Saved before the fights are watched: quitting during one keeps its outcome.
        self.save(saves::AUTO, false);
    }

    /// The top bar and the view shown under it; whether to play the week, and the
    /// seed of a fight to watch again.
    fn panels(&mut self, ui: &egui::Context) -> (bool, Option<u64>) {
        let mut play = false;
        let mut again = None;
        egui::TopBottomPanel::top("club").show(ui, |ui| play = self.top_bar(ui));
        // The map takes the whole panel, to its edges.
        if matches!(self.view, View::Map) {
            let frame = egui::Frame::central_panel(&ui.style()).inner_margin(0.0);
            egui::CentralPanel::default()
                .frame(frame)
                .show(ui, |ui| self.world_map(ui));
            return (play, again);
        }
        egui::CentralPanel::default().show(ui, |ui| {
            // Sideways when a table is wider than the window, at a large interface;
            // each view scrolls down on its own.
            egui::ScrollArea::horizontal()
                .auto_shrink(false)
                .show(ui, |ui| match self.view {
                    View::Menu => {
                        egui::ScrollArea::vertical().show(ui, |ui| self.menu(ui));
                    }
                    View::Roster => self.roster(ui),
                    View::Sheet(i) => self.sheet(ui, i),
                    View::Fights => again = self.fight_summary(ui),
                    View::Paper => self.paper(ui),
                    View::Colosseums => self.colosseums(ui),
                    View::Market => self.market(ui),
                    View::Staff => self.staff(ui),
                    View::Ludus => self.ludus(ui),
                    View::Outside(target) => self.outside(ui, target),
                    View::Rival(club) => self.rival_club(ui, club),
                    View::Wiki(entry) => self.wiki(ui, entry),
                    View::Map => {}
                });
        });
        (play, again)
    }

    /// The bar over every view; returns whether to play the week.
    fn top_bar(&mut self, ui: &mut egui::Ui) -> bool {
        let mut play = false;
        let date = self.state.date(&self.data);
        let phase = phase_key(date.phase(&self.data.calendar));
        // Two rows, each wrapped when the window is narrow or the interface large: the
        // club and its main actions, then where to go.
        ui.horizontal_wrapped(|ui| {
            ui.strong(named_club(&self.state.name));
            if let Some(titles) = titles_text(&self.state.ludus, &self.data) {
                ui.label(egui::RichText::new(titles).color(theme::BRONZE));
            }
            ui.separator();
            ui.strong(tr!(
                "top-date",
                season = date.season,
                week = date.week,
                phase = phase
            ));
            ui.separator();
            ui.strong(tr!("top-money", money = self.state.money));
            ui.separator();
            // Beside the button, so the week is not played without knowing.
            let unpaid = self.unpaid().into_iter().filter(|&u| u).count();
            if unpaid > 0 {
                let text = egui::RichText::new(tr!("menu-unpaid", count = unpaid))
                    .color(egui::Color32::LIGHT_RED);
                if ui
                    .link(text)
                    .on_hover_text(tr!("menu-unpaid-hint"))
                    .clicked()
                {
                    self.go_to(View::Roster);
                }
            }
            // On every view, as the game's main action, so the week is played from where
            // its decisions are taken.
            let next = egui::Button::new(egui::RichText::new(tr!("menu-next-week")).strong())
                .fill(theme::BRONZE.gamma_multiply(0.5));
            play = ui
                .add(next)
                .on_hover_text(tr!("menu-next-week-hint"))
                .clicked();
            let repeat = ui.add_enabled(
                self.state.journal.last.is_some(),
                egui::Button::new(tr!("menu-same-plan")),
            );
            if repeat.on_hover_text(tr!("menu-same-plan-hint")).clicked() {
                self.repeat_last_week();
            }
            ui.toggle_value(&mut self.game_open, tr!("game"));
            ui.toggle_value(&mut self.options_open, tr!("options"));
        });
        ui.horizontal_wrapped(|ui| {
            // Tighter than elsewhere: the tabs keep to one row up to a large interface.
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().button_padding.x = 8.0;
            if arrow_link(ui, !self.history.is_empty(), egui::Vec2::LEFT, tr!("back")) {
                self.back();
            }
            if arrow_link(ui, !self.forward.is_empty(), egui::Vec2::RIGHT, tr!("next")) {
                self.next();
            }
            ui.separator();
            let views = [
                (View::Menu, tr!("view-menu")),
                (View::Roster, tr!("view-roster")),
                (View::Fights, tr!("view-fights")),
                (View::Paper, tr!("view-paper")),
                (View::Colosseums, tr!("view-colosseums")),
                (View::Market, tr!("view-market")),
                (View::Staff, tr!("view-staff")),
                (View::Ludus, school_name(&self.state, &self.data)),
            ];
            let shown = views.iter().find(|(view, _)| *view == self.view);
            let shown = shown.map_or_else(|| tr!("view-go"), |(_, name)| name.clone());
            let mut tabs = |ui: &mut egui::Ui| {
                for (view, name) in &views {
                    let label = egui::SelectableLabel::new(self.view == *view, name);
                    let enabled = *view != View::Fights || !self.fights.is_empty();
                    if ui.add_enabled(enabled, label).clicked() {
                        self.go_to(*view);
                    }
                }
            };
            let names = views.iter().map(|(_, name)| name.as_str());
            if tabs_width(ui, names) <= ui.available_width() - TABS_RESERVE {
                tabs(ui);
            } else {
                // Folded into a list when a large interface leaves no room for a row.
                egui::ComboBox::from_id_salt("views")
                    .selected_text(shown)
                    .show_ui(ui, tabs);
            }
            ui.separator();
            let open = matches!(self.view, View::Wiki(_));
            let wiki = egui::SelectableLabel::new(open, tr!("view-wiki"));
            if ui.add(wiki).on_hover_text(tr!("view-wiki-hint")).clicked() {
                self.go_to(View::Wiki(Entry::CATEGORIES[0]));
            }
        });
        // On its own line: a long message would push the views out of the bar.
        if let Some(message) = &self.message {
            ui.label(message);
        }
        play
    }

    /// The general menu.
    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.heading(tr!("menu-title"));
        ui.label(tr!(
            "menu-club",
            club = named_club(&self.state.name),
            wealth = wealth_text(self.state.wealth),
            continent = continent_in(self.state.continent)
        ));
        ui.add_space(6.0);
        self.calendar(ui);
        let alerts = self.alerts();
        if !alerts.is_empty() {
            ui.add_space(6.0);
            ui.strong(tr!("menu-alerts"));
            for (alert, view) in alerts {
                // A link to where the player acts on it.
                if ui
                    .link(egui::RichText::new(alert).color(egui::Color32::LIGHT_RED))
                    .clicked()
                {
                    if view == View::Market {
                        // To sell, or to recruit when the club has nobody left.
                        self.market_tab = if self.state.active_fighters() == 0 {
                            MarketTab::FreeAgents
                        } else {
                            MarketTab::Yours
                        };
                    }
                    self.go_to(view);
                }
            }
        }
        ui.add_space(6.0);
        let max = self.data.economy.max_fighters;
        ui.label(tr!(
            "menu-active",
            active = self.state.active_fighters(),
            max = max
        ));
        for line in self.pending_lines() {
            ui.label(line);
        }
        if self.last_week.is_some() && ui.button(tr!("menu-read-paper")).clicked() {
            self.shown_issue = None;
            self.go_to(View::Paper);
        }
    }

    /// The season as a Roman calendar: its year since the founding of Rome in Roman
    /// numerals, then a cell per week in its phase's colour, the weeks played faded and
    /// the week to play ringed, and the phases' legend.
    fn calendar(&self, ui: &mut egui::Ui) {
        let rules = &self.data.calendar;
        let today = self.state.date(&self.data);
        let weeks = rules.season_weeks();
        egui::Frame::group(ui.style())
            .fill(ui.visuals().extreme_bg_color)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let year = year_text(self.state.week, &self.data).to_uppercase();
                    ui.label(egui::RichText::new(year).heading().color(theme::BRONZE));
                    let season = tr!(
                        "calendar-season",
                        season = today.season,
                        week = today.week,
                        weeks = weeks
                    );
                    ui.label(egui::RichText::new(season).weak());
                });
                let gap = 4.0;
                let count = f32::from(u16::try_from(weeks).unwrap_or(u16::MAX).max(1));
                // Rounded down: a row filled to the last fraction of a point wraps its
                // last week.
                let side = ((ui.available_width() - gap * (count - 1.0)) / count)
                    .floor()
                    .clamp(24.0, 48.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                    for week in 1..=weeks {
                        let date = Date {
                            season: today.season,
                            week,
                        };
                        week_cell(ui, date, today, side, rules);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for phase in PHASES {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 3.0, phase_color(phase));
                        let name = tr!("phase-name", phase = phase_key(phase));
                        ui.label(egui::RichText::new(name).small());
                    }
                });
            });
    }

    /// Each fighter's week as it was last week, when it may be had again: a duel,
    /// training, rest or a challenge the rival still accepts, its equipment refused as
    /// then. One-week activities (melee, title fight, journey) keep this week's plan.
    fn repeat_last_week(&mut self) {
        let Some(last) = &self.state.journal.last else {
            return;
        };
        for (i, report) in last.summary.reports.iter().enumerate() {
            let (Some(report), Some(plan)) = (report, self.decisions.plans.get_mut(i)) else {
                continue;
            };
            let again = match report.plan.activity {
                Activity::Fight(_) | Activity::Train | Activity::Rest => true,
                Activity::Challenge(id, rival) => {
                    self.state.may_challenge(i, id, rival, &self.data)
                }
                Activity::TitleFight(_) | Activity::Melee(_) | Activity::Travel(_) => false,
            };
            if again && self.state.fighters[i].status == Status::Active {
                plan.activity = report.plan.activity;
                plan.refused = report.plan.refused;
            }
        }
    }

    /// The moves decided for the week and the pending counter-offer.
    fn pending_lines(&self) -> Vec<String> {
        let moves = self.decisions.moves.iter().map(|&m| {
            tr!(
                "pending-market",
                what = move_text(m, &self.state, &self.data)
            )
        });
        let staff = self.decisions.staff.iter().map(|&m| {
            tr!(
                "pending-staff",
                what = staff_move_text(m, &self.state.staff_market)
            )
        });
        let counter = self.state.counter_offer.map(|(id, price)| {
            tr!(
                "pending-counter-offer",
                club = club_name(id.club, &self.state),
                price = price,
                fighter = rival_fighter_name(id, &self.state, &self.data)
            )
        });
        let school = school_name(&self.state, &self.data);
        let ludus = self.decisions.ludus.iter().map(|&m| {
            tr!(
                "pending-ludus",
                school = school.as_str(),
                what = ludus_move_text(m, &self.data)
            )
        });
        moves.chain(staff).chain(ludus).chain(counter).collect()
    }

    /// The title fights the club's fighter `i` may have this week and, in the season's
    /// opening week, the melee of each colosseum of the continent it is on, with their
    /// names.
    fn special_fights(&self, i: usize) -> Vec<(Activity, String)> {
        let data = &self.data;
        let here = self
            .state
            .fighters
            .get(i)
            .map_or(self.state.continent, |f| here(f, &self.state));
        let melees = data
            .world
            .colosseums_of(here)
            .filter(|_| self.state.opens_season(data))
            .map(|id| {
                let activity = Activity::Melee(id);
                let fee = data.world.entry_fee(id).unwrap_or(0);
                (activity, priced(activity, fee, data))
            });
        let titles = (0..data.world.colosseums.len())
            .filter_map(|c| u32::try_from(c).ok().map(ColosseumId))
            .filter(|&id| self.state.title_opponent(i, id, data).is_some())
            .map(|id| {
                let activity = Activity::TitleFight(id);
                (activity, activity_name(activity, data))
            });
        melees.chain(titles).collect()
    }

    /// The page of the club's fighter `index`: who it is and how it stands across the
    /// top, between the fighters before and after it; then its stats, its history and
    /// its week side by side. ← and → go to the fighters before and after, 1 to 4 pick
    /// its week's kind.
    fn sheet(&mut self, ui: &mut egui::Ui, index: usize) {
        let data = Rc::clone(&self.data);
        let data = &*data;
        if self.state.fighters.get(index).is_none() {
            self.view = View::Roster;
            return;
        }
        let special = self.special_fights(index);
        let neighbours = neighbours(&self.state, index);
        let free = self.keys_free();
        let pressed = |action: Action| free && self.bindings.pressed(ui.ctx(), &action);
        let mut goto = if pressed(Action::PreviousFighter) {
            neighbours[0]
        } else if pressed(Action::NextFighter) {
            neighbours[1]
        } else {
            None
        };
        let picked = (0..WeekKind::ALL.len())
            .find(|&n| pressed(Action::Week(n)))
            .map(|n| WeekKind::ALL[n]);
        let state = &self.state;
        let f = &state.fighters[index];
        let named = neighbours.map(|n| n.map(|i| (i, fighter_name(i, &state.fighters[i], data))));
        let (list, clicked) = sheet_header(ui, index, f, named, data);
        goto = goto.or(clicked);
        // As it is sent out this week, shown at once when the player changes it.
        let plan = self.decisions.plans.get(index);
        let loadout = plan.map_or(f.loadout, |p| p.loadout);
        let best = best_stats(state);
        let profile = |ui: &mut egui::Ui| {
            egui::ScrollArea::vertical()
                .id_salt("profile")
                .show(ui, |ui| {
                    full_portrait(ui, f, loadout);
                    profile(ui, f, (best, None), data);
                });
        };
        let weeks = self.histories.get(index).map_or(&[][..], Vec::as_slice);
        let week = SheetWeek {
            i: index,
            plan: self.decisions.plans.get_mut(index),
            orders: self.decisions.orders.get_mut(index),
            special: &special,
            likely: &mut self.likely,
        };
        let week = |ui: &mut egui::Ui| {
            egui::ScrollArea::vertical()
                .id_salt("week")
                .show(ui, |ui| week_panel(ui, f, week, picked, state, data));
        };
        if ui.available_width() >= SHEET_WIDE {
            three_columns(ui, profile, |ui| history(ui, weeks), week);
        } else {
            let left = |ui: &mut egui::Ui| {
                profile(ui);
                history(ui, weeks);
            };
            side_by_side(ui, left, week);
        }
        if list {
            self.go_to(View::Roster);
        } else if let Some(i) = goto {
            // Another sheet in place of this one: going through them fills no history.
            self.view = View::Sheet(i);
        }
    }

    /// The fight summary, a card per fight, two side by side; returns the seed of a
    /// fight to watch again.
    fn fight_summary(&self, ui: &mut egui::Ui) -> Option<u64> {
        let mut again = None;
        ui.heading(tr!("view-fights"));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (row, pair) in self.fights.chunks(2).enumerate() {
                ui.columns(2, |columns| {
                    for (column, report) in columns.iter_mut().zip(pair) {
                        if fight_card(column, report, &self.state, &self.data) {
                            again = Some(report.fight.seed);
                        }
                    }
                });
                if row + 1 < self.fights.len().div_ceil(2) {
                    ui.add_space(8.0);
                }
            }
            let played = self.state.journal.last.iter();
            for (id, before) in played.flat_map(|w| &w.summary.rankings_before) {
                ui.add_space(8.0);
                ranking_recap(ui, *id, before, &self.state, &self.data);
            }
        });
        again
    }

    /// Opens `view` from the current one, which « Retour » comes back to; « Suivant »
    /// has nothing left to open again, as in a browser.
    fn go_to(&mut self, view: View) {
        let view = self.followed(view);
        if view != self.view {
            self.history.push(self.view);
            self.forward.clear();
            self.view = view;
        }
    }

    /// `view`, or the page of where its fighter went if it is out of the club and gone
    /// elsewhere.
    fn followed(&self, view: View) -> View {
        let View::Outside(target) = view else {
            return view;
        };
        let contender = match target {
            Target::Rival(id) => Contender::Rival(id),
            Target::FreeAgent(a) => Contender::FreeAgent(a),
        };
        contender_view(self.state.whereabouts(contender))
    }

    /// Back to the view the current one was opened from.
    fn back(&mut self) {
        if let Some(view) = self.history.pop() {
            self.forward.push(self.view);
            self.view = view;
        }
    }

    /// Opens again the view « Retour » left.
    fn next(&mut self) {
        if let Some(view) = self.forward.pop() {
            self.history.push(self.view);
            self.view = view;
        }
    }

    /// Whether the screen's keys reach it: Échap, Espace and the sheet's keys belong to
    /// the windows laid over the screen while they are open.
    fn keys_free(&self) -> bool {
        !self.options_open
            && !self.game_open
            && self.held.is_none()
            && self.state.starters.is_empty()
            && self.terms_draft.is_none()
    }

    /// Watches all the week's `fights` at once.
    fn watch(&self, fights: Vec<Watched>) -> Transition {
        let data = Rc::clone(&self.data);
        let screen = CombatScreen::watch(data, fights, self.bindings.clone())
            .keeping_settings_in(self.saves.clone());
        Transition::Push(Box::new(screen))
    }

    /// Debug builds: reloads the design data once a `data/` file changed, and runs
    /// the console's command.
    fn debug_tools(&mut self, ui: &egui::Context) {
        if self.data_watch.changed() {
            // ponytail: a file adding or removing a class, colosseum… breaks the game's
            // indices; restart the game for those.
            self.message = Some(match DesignData::load() {
                Ok(data) => {
                    self.data = Rc::new(data);
                    "data/ reloaded".to_owned()
                }
                Err(e) => format!("data/ not reloaded: {e}"),
            });
        }
        if let Some(command) = self.console.window(ui) {
            let answer = self.run_debug(command);
            self.console.answer(answer);
        }
    }

    /// Runs a command of the debug console; returns its answer.
    fn run_debug(&mut self, command: debug::Command) -> String {
        match command {
            debug::Command::Money(n) => {
                self.state.money += n;
                format!("money: {}", self.state.money)
            }
            debug::Command::Weeks(n) => {
                let mut played = 0;
                while played < n && self.state.starters.is_empty() && self.can_play() {
                    self.next_week();
                    self.to_watch.clear();
                    played += 1;
                }
                format!("{played} weeks played, now week {}", self.state.week)
            }
            debug::Command::Fight(only) => {
                let (state, plans) = (&self.state, &mut self.decisions.plans);
                for (i, (f, plan)) in state.fighters.iter().zip(plans).enumerate() {
                    if only.is_none_or(|only| only == i) && f.status == Status::Active {
                        let here = f.location.unwrap_or(state.continent);
                        plan.activity = Activity::Fight(self.data.world.first_colosseum(here));
                    }
                }
                if self.state.starters.is_empty() && self.can_play() {
                    self.next_week();
                }
                format!("{} fights this week", self.to_watch.len())
            }
        }
    }
}

impl Screen for ClubScreen {
    fn update(&mut self, ui: &egui::Context, _assets: &Assets, audio: &mut Audio) -> Transition {
        if debug::ON {
            self.debug_tools(ui);
        }
        if !self.to_watch.is_empty() {
            let fights = std::mem::take(&mut self.to_watch);
            return self.watch(fights);
        }
        let keys = self.keys_free();
        if keys && self.bindings.pressed(ui, &Action::Quit) {
            if self.view == View::Menu {
                return Transition::Pop;
            }
            self.go_to(View::Menu);
        }
        // The mouse's back and forward buttons, as in a browser.
        if ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Extra1)) {
            self.back();
        }
        if ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Extra2)) {
            self.next();
        }
        let mut play = keys && self.bindings.pressed(ui, &Action::NextWeek);
        self.portraits.open(ui);
        let (top, again) = self.panels(ui);
        self.portraits.collect(ui);
        play |= top;
        if let Some(failed) =
            options::window(ui, audio, self.saves.as_deref(), &mut self.options_open)
        {
            self.message = Some(failed);
        }
        self.terms_window(ui);
        if self.game_window(ui) {
            return Transition::Pop;
        }
        if let Some(seed) = again {
            let all = to_watch(&self.fights, &self.state, &self.data);
            let fight: Vec<Watched> = all.into_iter().filter(|w| w.arena.seed == seed).collect();
            return self.watch(fight);
        }
        self.no_fighter_window(ui);
        self.starter_window(ui);
        if play && self.state.starters.is_empty() {
            if !self.can_play() {
                self.held = Some(Held::NoFighter);
            } else if self.blockers().is_empty() {
                self.next_week();
            } else {
                self.held = Some(Held::Blockers);
            }
        }
        if self.blockers_window(ui) {
            self.next_week();
        }
        Transition::None
    }

    fn draw(&self, assets: &Assets) {
        self.portraits.draw(assets, &self.data);
        clear_background(BACKGROUND);
    }
}

/// Why the week was not played when asked: the window laid over the screen instead.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    /// The club has no fighter to play it with.
    NoFighter,
    /// Something the player may not mean to play it with (`ClubScreen::blockers`).
    Blockers,
}

#[cfg(test)]
mod tests;
