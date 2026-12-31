//! A fighter's week on its sheet: its kind, where, against whom, its orders and what it is
//! foreseen to do.

use lanista_core::colosseum::{ColosseumId, Contender, Continent};
use lanista_core::design_data::DesignData;
use lanista_core::fighter::care::CareRules;
use lanista_core::fighter::career::{Activity, CareerFighter, Duty, Orders, Status, WeekPlan};
use lanista_core::fighter::equipment::Refused;
use lanista_core::state::GameState;
use macroquad::prelude::*;
use reesch::egui;

use super::fighter_sheet::FEE_WIDTH;
use super::widgets::CHIP_ICON_GAP;
use crate::lang::tr;
use crate::texts::{
    arena_effect, arena_name, challenger_text, change, class_name, colosseum_name, contender_name,
    continent_in, continent_name, loadout_name, range_texts, stat_names,
};
use crate::theme::{self, Icon};

/// Turns to rest a special fight no longer offered (not in `special`), and drops care
/// and refused armour that no longer apply: run every frame, the sheet open or not. A
/// fight the club cannot pay is kept, to be shown as such (`GameState::unpaid`), and
/// `next_week` drops it.
pub(super) fn settle_plan(
    plan: &mut WeekPlan,
    fighter: &CareerFighter,
    special: &[(Activity, String)],
    (state, care): (&GameState, &CareRules),
) {
    if matches!(plan.activity, Activity::TitleFight(_) | Activity::Melee(_))
        && !special.iter().any(|(a, _)| *a == plan.activity)
    {
        plan.activity = Activity::Rest;
    }
    let cost = fighter.care_cost(care);
    if cost == 0 || i64::from(cost) > state.money {
        plan.care = false;
    }
    if !plan.activity.fights() {
        plan.refused = Refused::NONE;
    }
}

/// Whether the club's fighter `i`'s week (`plan`) is not what its `orders` give, both
/// settled (`settle_plan`).
pub(super) fn exception(
    plan: &WeekPlan,
    orders: Orders,
    i: usize,
    special: &[(Activity, String)],
    (state, care): (&GameState, &CareRules),
    data: &DesignData,
) -> bool {
    ordered(orders, i, special, (state, care), data).activity != plan.activity
}

/// The club's fighter `i`'s week under `orders` (`GameState::ordered_plan`), settled.
pub(super) fn ordered(
    orders: Orders,
    i: usize,
    special: &[(Activity, String)],
    (state, care): (&GameState, &CareRules),
    data: &DesignData,
) -> WeekPlan {
    let mut plan = state.ordered_plan(i, orders, data);
    if let Some(f) = state.fighters.get(i) {
        settle_plan(&mut plan, f, special, (state, care));
    }
    plan
}

/// The kinds of week a sheet's five buttons choose between, keys 1 to 5 in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WeekKind {
    Rest,
    Train,
    /// A duel: in a colosseum, a challenge or a title fight.
    Fight,
    Melee,
    Travel,
}

impl WeekKind {
    pub(super) const ALL: [Self; 5] = [
        Self::Rest,
        Self::Train,
        Self::Fight,
        Self::Melee,
        Self::Travel,
    ];

    fn of(activity: Activity) -> Self {
        match activity {
            Activity::Rest => Self::Rest,
            Activity::Train => Self::Train,
            Activity::Fight(_) | Activity::TitleFight(_) | Activity::Challenge(..) => Self::Fight,
            Activity::Melee(_) => Self::Melee,
            Activity::Travel(_) => Self::Travel,
        }
    }

    pub(super) fn name(self) -> String {
        match self {
            Self::Rest => tr!("week-kind-rest"),
            Self::Train => tr!("week-kind-train"),
            Self::Fight => tr!("week-kind-fight"),
            Self::Melee => tr!("week-kind-melee"),
            Self::Travel => tr!("week-kind-travel"),
        }
    }

    /// The week of this kind a click turns `current` into, for fighter `f`: `current`
    /// itself if of this kind, else training only at home, a fight in the first
    /// colosseum the club can pay for on the continent `f` is on, the first melee of
    /// `special`, or the journey home, from home to the first other continent, if the
    /// club can pay for it; `None` if there is none.
    pub(super) fn week(
        self,
        current: Activity,
        special: &[(Activity, String)],
        (state, f): (&GameState, &CareerFighter),
        data: &DesignData,
    ) -> Option<Activity> {
        if Self::of(current) == self {
            return Some(current);
        }
        let here = here(f, state);
        match self {
            Self::Rest => Some(Activity::Rest),
            Self::Train => (here == state.continent).then_some(Activity::Train),
            Self::Fight => data
                .world
                .colosseums_of(here)
                .find(|&id| {
                    data.world
                        .entry_fee(id)
                        .is_some_and(|fee| i64::from(fee) <= state.money)
                })
                .map(Activity::Fight),
            Self::Melee => special
                .iter()
                .map(|&(a, _)| a)
                .find(|a| matches!(a, Activity::Melee(_))),
            Self::Travel => destinations(here, state.continent)
                .next()
                .filter(|_| i64::from(data.world.travel_fee) <= state.money)
                .map(Activity::Travel),
        }
    }
}

/// The continent the club's fighter `f` is on: its club's if it has no place.
pub(super) fn here(f: &CareerFighter, state: &GameState) -> Continent {
    f.location.unwrap_or(state.continent)
}

/// Where a fighter on `here` may travel, `home` first: every other continent.
fn destinations(here: Continent, home: Continent) -> impl Iterator<Item = Continent> {
    std::iter::once(home)
        .chain(Continent::ALL.into_iter().filter(move |&c| c != home))
        .filter(move |&c| c != here)
}

/// What the week column of a fighter's page changes: the club's fighter `i`'s plan and
/// orders, with the special fights it may have and the likely opponents found so far.
pub(super) struct SheetWeek<'a> {
    pub(super) i: usize,
    pub(super) plan: Option<&'a mut WeekPlan>,
    pub(super) orders: Option<&'a mut Orders>,
    pub(super) special: &'a [(Activity, String)],
    pub(super) likely: &'a mut Option<Likely>,
}

/// A fighter's week: its kind among four buttons (or `picked` by its key), where, against
/// whom, its orders, then what the week should leave it with.
pub(super) fn week_panel(
    ui: &mut egui::Ui,
    f: &CareerFighter,
    week: SheetWeek,
    picked: Option<WeekKind>,
    state: &GameState,
    data: &DesignData,
) {
    ui.heading(tr!("sheet-this-week"));
    let SheetWeek {
        i,
        plan: Some(plan),
        orders,
        special,
        likely,
    } = week
    else {
        return;
    };
    if f.status != Status::Active {
        ui.label(tr!("sheet-career-over"));
        return;
    }
    let care = state.care_rules(data);
    settle_plan(plan, f, special, (state, &care));
    let clicked = kind_buttons(ui, plan.activity, special, (state, f), data);
    if let Some(kind) = picked.or(clicked).filter(|_| !f.homebound)
        && let Some(activity) = kind.week(plan.activity, special, (state, f), data)
    {
        plan.activity = activity;
        settle_plan(plan, f, special, (state, &care));
    }
    match WeekKind::of(plan.activity) {
        WeekKind::Fight => {
            small_section(ui, &tr!("plan-where"));
            fight_places(ui, plan, (f, special), state, data);
            small_section(ui, &tr!("plan-opponent"));
            opponent(ui, plan, (i, likely), state, data);
        }
        WeekKind::Melee => {
            small_section(ui, &tr!("plan-where"));
            melee_places(ui, plan, special, state, data);
            ui.label(egui::RichText::new(tr!("plan-melee-opponents")).weak());
        }
        WeekKind::Travel => {
            small_section(ui, &tr!("plan-where-to"));
            travel_places(ui, plan, f, state, data);
        }
        WeekKind::Rest | WeekKind::Train => {}
    }
    if let Some(id) = plan.activity.colosseum() {
        let arena = data.world.arena(id);
        ui.label(tr!("colosseum-arena-chip", arena = arena_name(arena)))
            .on_hover_text(arena_effect(arena));
    }
    small_section(ui, &tr!("plan-orders"));
    week_orders(ui, plan, f, (state, &care), data);
    if let Some(orders) = orders {
        if plan.activity.fights() {
            surrender_picker(ui, orders, f, data);
        }
        if let Some(duty) = Duty::repeating(plan.activity)
            && exception(plan, *orders, i, special, (state, &care), data)
        {
            let button = ui.button(tr!("sheet-make-orders"));
            if button
                .on_hover_text(tr!("sheet-make-orders-hint"))
                .clicked()
            {
                orders.activity = duty;
            }
        }
    }
    ui.add_space(8.0);
    forecast(ui, plan, f, (state, &care), data);
}

/// A sheet's small heading: its name in small capitals of bronze.
fn small_section(ui: &mut egui::Ui, name: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(name).small().color(theme::BRONZE));
}

/// The five kinds of week, the `current` one's lit, each with its key; one with no
/// week to have (no melee this week, no fight to pay for) faded, all of them for a
/// fighter on its way to the club it just joined. Returns the one clicked.
fn kind_buttons(
    ui: &mut egui::Ui,
    current: Activity,
    special: &[(Activity, String)],
    (state, f): (&GameState, &CareerFighter),
    data: &DesignData,
) -> Option<WeekKind> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        // Tighter than other buttons, for the five and their keys to fit the column.
        ui.spacing_mut().button_padding.x = 4.0;
        ui.spacing_mut().item_spacing.x = 6.0;
        let spacing = ui.spacing().item_spacing.x;
        let font = egui::TextStyle::Button.resolve(ui.style());
        let text_width = |text: String| {
            let color = egui::Color32::PLACEHOLDER;
            ui.fonts(|fonts| fonts.layout_no_wrap(text, font.clone(), color).size().x)
        };
        // Each as wide as its name and key, and an equal share of what is left; a text
        // too big for one row goes on to the next.
        let widths = WeekKind::ALL.map(|kind| text_width(kind.name()));
        let around = 2.0 * ui.spacing().button_padding.x + spacing + text_width("5".to_owned());
        #[expect(clippy::cast_precision_loss, reason = "five buttons")]
        let count = WeekKind::ALL.len() as f32;
        let taken = widths.iter().sum::<f32>() + count * around + (count - 1.0) * spacing;
        // A point kept for the rounding of the positions.
        let share = ((ui.available_width() - taken - 1.0) / count).max(0.0);
        for (n, (kind, width)) in WeekKind::ALL.into_iter().zip(widths).enumerate() {
            let button = egui::Button::new(kind.name())
                .selected(WeekKind::of(current) == kind)
                .shortcut_text((n + 1).to_string())
                .min_size(egui::vec2(width + around + share, 32.0));
            let possible = !f.homebound && kind.week(current, special, (state, f), data).is_some();
            if ui.add_enabled(possible, button).clicked() {
                clicked = Some(kind);
            }
        }
    });
    clicked
}

/// A place to fight in, a row the width of the column: its `name` lit when `selected`,
/// faded unless `enabled`, then its entry `fee`. Returns whether it was clicked.
fn place_row(ui: &mut egui::Ui, selected: bool, enabled: bool, name: String, fee: u32) -> bool {
    ui.horizontal(|ui| {
        // The fee's room grows with the size of the text (`theme::set_text_size`).
        let text = egui::TextStyle::Body.resolve(ui.style()).size / theme::BODY_SIZE;
        let width = (ui.available_width() - FEE_WIDTH * text).max(0.0);
        let button = egui::Button::new(name)
            .selected(selected)
            .min_size(egui::vec2(width, 0.0));
        let clicked = ui.add_enabled(enabled, button).clicked();
        fee_label(ui, fee);
        clicked
    })
    .inner
}

/// An entry fee, money the club pays: the coin and its amount, or « gratuit ».
fn fee_label(ui: &mut egui::Ui, fee: u32) {
    let response = if fee == 0 {
        ui.label(egui::RichText::new(tr!("plan-free")).weak())
    } else {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = CHIP_ICON_GAP;
            ui.add(Icon::Money.image(ui.ctx()));
            ui.label(fee.to_string());
        })
        .response
    };
    response.on_hover_text(tr!("plan-fee-hint"));
}

/// Where the fighter `f` duels: a row per colosseum of the continent it is on, then its
/// title fights, each with its fee, those the club cannot pay for faded; elsewhere is
/// a journey first (`travel_places`).
fn fight_places(
    ui: &mut egui::Ui,
    plan: &mut WeekPlan,
    (f, special): (&CareerFighter, &[(Activity, String)]),
    state: &GameState,
    data: &DesignData,
) {
    let money = state.money;
    for id in data.world.colosseums_of(here(f, state)) {
        let fee = data.world.entry_fee(id).unwrap_or(0);
        let affordable = i64::from(fee) <= money;
        let here =
            matches!(plan.activity, Activity::Fight(c) | Activity::Challenge(c, _) if c == id);
        if place_row(ui, here, affordable, colosseum_name(id, data), fee) && !here {
            plan.activity = Activity::Fight(id);
        }
    }
    for &(activity, ref name) in special {
        if let Activity::TitleFight(id) = activity {
            let fee = data.world.entry_fee(id).unwrap_or(0);
            if place_row(ui, plan.activity == activity, true, name.clone(), fee) {
                plan.activity = activity;
            }
        }
    }
}

/// Where the fighter `f` travels: a row per other continent, home first, each with the
/// journey's price, faded if the club cannot pay for it; or, on its way to the club it
/// just joined, where it goes.
fn travel_places(
    ui: &mut egui::Ui,
    plan: &mut WeekPlan,
    f: &CareerFighter,
    state: &GameState,
    data: &DesignData,
) {
    if f.homebound {
        ui.label(tr!(
            "plan-homebound",
            continent = continent_in(state.continent)
        ));
        return;
    }
    let fee = data.world.travel_fee;
    let affordable = i64::from(fee) <= state.money;
    for to in destinations(here(f, state), state.continent) {
        let mut name = continent_name(to);
        if to == state.continent {
            name = tr!("continent-home", continent = name);
        }
        let chosen = plan.activity == Activity::Travel(to);
        if place_row(ui, chosen, affordable, name, fee) {
            plan.activity = Activity::Travel(to);
        }
    }
    ui.label(egui::RichText::new(tr!("plan-travel-hint")).small().weak());
}

/// Where the fighter fights the season's opening melee: a row per melee of `special`,
/// each with its fee.
fn melee_places(
    ui: &mut egui::Ui,
    plan: &mut WeekPlan,
    special: &[(Activity, String)],
    state: &GameState,
    data: &DesignData,
) {
    for &(activity, _) in special {
        let Activity::Melee(id) = activity else {
            continue;
        };
        let fee = data.world.entry_fee(id).unwrap_or(0);
        let affordable = i64::from(fee) <= state.money;
        let selected = plan.activity == activity;
        if place_row(
            ui,
            selected,
            affordable || selected,
            colosseum_name(id, data),
            fee,
        ) {
            plan.activity = activity;
        }
    }
}

/// The week, the club's fighter and its activity its likely opponents are found for.
type LikelyKey = (u64, usize, Activity);

/// The likely opponents found for a key (`GameState::likely_opponents`).
pub(super) type Likely = (LikelyKey, Option<(usize, Vec<Contender>)>);

/// Whom the club's fighter `i` duels: in a colosseum, the opponent its rating likely
/// brings, as the recruiter sees it, or a rival it challenges; in a title fight, the
/// one it meets. The likely opponents are found again in `cache` only when the key
/// changes, as it takes a while.
fn opponent(
    ui: &mut egui::Ui,
    plan: &mut WeekPlan,
    (i, cache): (usize, &mut Option<Likely>),
    state: &GameState,
    data: &DesignData,
) {
    let Some(id) = plan.activity.colosseum() else {
        return;
    };
    let title = matches!(plan.activity, Activity::TitleFight(_));
    let rated = if title {
        plan.activity
    } else {
        Activity::Fight(id)
    };
    let key = (state.week, i, rated);
    if cache.as_ref().is_none_or(|(k, _)| *k != key) {
        *cache = Some((key, state.likely_opponents(i, rated, data)));
    }
    let rosters = state.rosters();
    let likely = cache
        .as_ref()
        .and_then(|(_, l)| l.as_ref())
        .map_or(&[][..], |(_, l)| l.as_slice());
    let first = likely
        .first()
        .and_then(|&o| rosters.fighter(o).map(|f| (o, f)));
    let likely_text = first.map_or_else(
        || tr!("plan-opponent-ranking"),
        |(o, f)| {
            tr!(
                "plan-opponent-likely",
                name = contender_name(o, state, data),
                class = class_name(f, data)
            )
        },
    );
    if title {
        ui.label(likely_text);
    } else {
        opponent_list(ui, plan, (i, id), likely_text, state, data);
    }
    if plan.activity != rated {
        return;
    }
    let Some((_, f)) = first else {
        return;
    };
    let others = likely.len() - 1;
    if others > 0 {
        ui.label(egui::RichText::new(tr!("plan-likely-others", others = others)).weak());
    }
    let scouting = state.scouting(data);
    egui::Grid::new("likely opponent").show(ui, |ui| {
        for (stat, seen) in stat_names()
            .into_iter()
            .zip(range_texts(f, &scouting, data))
        {
            ui.label(stat);
            ui.label(seen);
            ui.end_row();
        }
    });
}

/// The opponents the club's fighter `i` may duel in colosseum `id`: the one its rating
/// brings (`likely`), then, at home or where it is ranked, the residents it may
/// challenge, best ranked first, those who would refuse faded.
fn opponent_list(
    ui: &mut egui::Ui,
    plan: &mut WeekPlan,
    (i, id): (usize, ColosseumId),
    likely: String,
    state: &GameState,
    data: &DesignData,
) {
    let chosen = match plan.activity {
        Activity::Challenge(at, rival) if at == id => challenger_text(id, rival, state, data),
        _ => likely.clone(),
    };
    let home = data
        .world
        .colosseum(id)
        .is_some_and(|r| r.continent == state.continent);
    let colosseum = usize::try_from(id.0)
        .ok()
        .and_then(|c| state.colosseums.get(c));
    let ranked =
        colosseum.is_some_and(|c| c.ranking.iter().any(|r| r.contender == Contender::Club(i)));
    egui::ComboBox::from_id_salt("opponent")
        .selected_text(chosen)
        .width(ui.available_width())
        .wrap()
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut plan.activity, Activity::Fight(id), likely);
            let Some(colosseum) = colosseum.filter(|_| home || ranked) else {
                return;
            };
            for rating in colosseum.active_ranking(state.rosters()) {
                let Contender::Rival(r) = rating.contender else {
                    continue;
                };
                let name = contender_name(rating.contender, state, data);
                let accepts = state.may_challenge(i, id, r, data);
                let grudge = state.rival_fighter(r).is_some_and(|o| {
                    state
                        .fighters
                        .get(i)
                        .is_some_and(|me| me.bears_grudge(o.id))
                });
                let text = tr!(
                    "plan-challenge-rival",
                    name = name,
                    elo = rating.elo,
                    grudge = if grudge { "true" } else { "false" },
                    accepts = if accepts { "true" } else { "false" }
                );
                ui.add_enabled_ui(accepts, |ui| {
                    ui.selectable_value(&mut plan.activity, Activity::Challenge(id, r), text);
                });
            }
        });
}

/// What the fighter takes into its week: its loadout, what it trains, care at the
/// price of the club's `care`, the colosseum's armour refused in a fight, what it
/// gains and risks beside it.
fn week_orders(
    ui: &mut egui::Ui,
    plan: &mut WeekPlan,
    fighter: &CareerFighter,
    (state, care): (&GameState, &CareRules),
    data: &DesignData,
) {
    // The loadout, changed freely from one week to the next.
    let loadouts = data.class(fighter.class).map_or(0, |c| c.loadouts.len());
    ui.horizontal_wrapped(|ui| {
        ui.label(tr!("plan-weapons"));
        for loadout in 0..loadouts {
            let name = loadout_name(fighter, loadout, data);
            ui.selectable_value(&mut plan.loadout, loadout, name);
        }
    });
    if plan.activity == Activity::Train {
        // The stat its training aims at, kept from one week to the next.
        let names = stat_names();
        let all = tr!("plan-focus-all");
        let text = plan.focus.and_then(|i| names.get(i)).unwrap_or(&all);
        egui::ComboBox::from_id_salt("focus")
            .selected_text(tr!("plan-focus", stat = text.as_str()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut plan.focus, None, &all);
                for (i, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut plan.focus, Some(i), name);
                }
            });
    }
    let cost = fighter.care_cost(care);
    if cost == 0 {
        // Nothing to heal.
    } else if i64::from(cost) > state.money {
        let text = tr!("plan-care-unaffordable", cost = cost);
        ui.add_enabled(false, egui::Checkbox::new(&mut plan.care, text));
    } else {
        ui.checkbox(&mut plan.care, tr!("plan-care", cost = cost));
    }
    let fights = plan.activity.fights();
    // The colosseum's armour, refused for fame; nothing to refuse without a fight.
    if fights {
        let fame = data.fighter.fame.refused_armour;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut plan.refused.armour, tr!("plan-no-armour"));
            ui.colored_label(theme::LAUREL, tr!("plan-no-armour-gain", fame = fame));
            ui.colored_label(theme::BLOOD, tr!("plan-no-armour-risk"));
        });
    }
    let ill = fighter.illness.is_some_and(|i| !i.fight_advised());
    if ill && fights {
        ui.colored_label(egui::Color32::LIGHT_RED, tr!("plan-fight-ill-advised"));
    }
}

/// What the week should leave the fighter with, in a frame: its form after it and, in
/// a fight, its risk of injury and the entry fee; the care's price if it is cared for.
fn forecast(
    ui: &mut egui::Ui,
    plan: &WeekPlan,
    f: &CareerFighter,
    (state, care): (&GameState, &CareRules),
    data: &DesignData,
) {
    egui::Frame::group(ui.style())
        .fill(ui.visuals().extreme_bg_color)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(tr!("plan-forecast"))
                    .strong()
                    .color(theme::BRONZE),
            );
            let coaching = state.staff_effects(data).coaching;
            let before = f.form.value();
            let after = f
                .form_after_week(plan.activity, coaching, &data.fighter)
                .value();
            let color = match after.cmp(&before) {
                std::cmp::Ordering::Less => theme::BLOOD,
                std::cmp::Ordering::Equal => ui.visuals().text_color(),
                std::cmp::Ordering::Greater => theme::LAUREL,
            };
            ui.colored_label(color, change(&tr!("roster-form"), before, after));
            if let Some(id) = plan.activity.colosseum() {
                let risk = format!("{:.0}", f.injury_risk(&data.fighter) * 100.0);
                ui.label(tr!("plan-forecast-injury", percent = risk))
                    .on_hover_text(tr!("plan-forecast-injury-hint"));
                let fee = data.world.entry_fee(id).unwrap_or(0);
                ui.horizontal(|ui| {
                    ui.label(tr!("plan-forecast-fee"));
                    fee_label(ui, fee);
                });
            }
            let cost = f.care_cost(care);
            if plan.care && cost > 0 {
                ui.label(tr!("plan-forecast-care", cost = cost));
            }
        });
}

/// When the club's `fighter` gives up, a standing order: at its own threshold, from its
/// temperament, or at one of `PersonalityRules::surrender_orders`.
fn surrender_picker(
    ui: &mut egui::Ui,
    orders: &mut Orders,
    fighter: &CareerFighter,
    data: &DesignData,
) {
    let name = |order: Option<u32>| match order {
        None => tr!(
            "plan-surrender-own",
            percent = fighter
                .personality
                .surrender_hp(100, &data.fighter.personality)
        ),
        Some(0) => tr!("plan-surrender-never"),
        Some(percent) => tr!("plan-surrender-at", percent = percent),
    };
    let chosen = name(orders.surrender);
    egui::ComboBox::from_id_salt("surrender")
        .selected_text(tr!("plan-surrender", choice = chosen.as_str()))
        .wrap()
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut orders.surrender, None, name(None));
            for &percent in &data.fighter.personality.surrender_orders {
                ui.selectable_value(&mut orders.surrender, Some(percent), name(Some(percent)));
            }
        })
        .response
        .on_hover_text(tr!("plan-surrender-hint"));
}
