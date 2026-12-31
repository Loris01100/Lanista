//! The fighter list: a card per fighter in activity, the former ones below.

use lanista_core::colosseum::{ColosseumId, Contender, Continent};
use lanista_core::design_data::DesignData;
use lanista_core::fighter::career::{Activity, CareerFighter, Duty, Orders, Status, WeekPlan};
use lanista_core::fighter::form::Form;
use lanista_core::fighter::injury::Injury;
use lanista_core::fighter::morale::Morale;
use lanista_core::state::GameState;
use reesch::egui;

use super::{
    ClubScreen, View, chip, exception, fraction, injury_icon, meter_sized, ordered, settle_plan,
    wrapped_chip,
};
use crate::lang::tr;
use crate::portrait::{self, Shot};
use crate::texts::{
    activity_name, class_name, colosseum_rules_name, condition_text, continent_name,
    date_in_sentence, duty_name, illness_effect, illness_text, injury_effect, injury_text,
    loadout_name, record_text, stage_name, unsellable_text,
};
use crate::theme::{self, Icon};

/// Width a card needs: the bars and their names, the tags beside the name.
const CARD_WIDTH: f32 = 420.0;
/// Side of the fighter's picture on its card: three times its drawing's.
const PORTRAIT: f32 = 96.0;
/// Width of the bars beside it.
const BAR_WIDTH: f32 = 140.0;

impl ClubScreen {
    /// A card per fighter in activity, side by side as the width allows: its name,
    /// class and age, its fame as a tag, its form and morale as bars, its health and its week as
    /// tags; the former fighters below, folded.
    pub(super) fn roster(&mut self, ui: &mut egui::Ui) {
        ui.heading(tr!("view-roster"));
        ui.label(egui::RichText::new(tr!("roster-intro")).small().weak());
        ui.add_space(4.0);
        let data = &self.data;
        let state = &self.state;
        let care = state.care_rules(data);
        let special: Vec<_> = (0..state.fighters.len())
            .map(|i| self.special_fights(i))
            .collect();
        let mut all = None;
        let mut goto = None;
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("orders-all")
                .selected_text(tr!("roster-orders-all"))
                .show_ui(ui, |ui| {
                    for duty in duties(state, state.continent, data) {
                        ui.selectable_value(&mut all, Some(duty), duty_name(duty, data));
                    }
                });
            if ui.button(tr!("roster-map")).clicked() {
                goto = Some(View::Map);
            }
        });
        ui.add_space(4.0);
        let unpaid = state.unpaid(&self.decisions, data);
        let decisions = &mut self.decisions;
        let mut cards: Vec<_> = state
            .fighters
            .iter()
            .zip(decisions.plans.iter_mut().zip(&mut decisions.orders))
            .enumerate()
            .filter(|(_, (f, _))| f.status == Status::Active)
            .collect();
        let width = ui.available_width();
        let per_row = if width >= 3.0 * CARD_WIDTH {
            3
        } else if width >= 2.0 * CARD_WIDTH {
            2
        } else {
            1
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            for row in cards.chunks_mut(per_row) {
                ui.columns(per_row, |columns| {
                    for (ui, (i, (f, (plan, orders)))) in columns.iter_mut().zip(row.iter_mut()) {
                        let (i, special, club) = (*i, &special[*i], (state, &care));
                        let before = **orders;
                        if let Some(duty) = all {
                            orders.activity = duty;
                        }
                        settle_plan(plan, f, special, club);
                        let apart = exception(plan, before, i, special, club, data);
                        let week = (&**plan, &mut **orders, apart, unpaid[i]);
                        if fighter_card(ui, i, f, week, state, data) {
                            goto = Some(View::Sheet(i));
                        }
                        // New orders: this week follows them.
                        if **orders != before {
                            plan.activity = ordered(**orders, i, special, club, data).activity;
                        }
                    }
                });
                ui.add_space(6.0);
            }
            if let Some(i) = former(ui, state, data) {
                goto = Some(View::Sheet(i));
            }
        });
        if let Some(view) = goto {
            self.go_to(view);
        }
    }
}

/// "Flamma", or "n° 2" for a fighter without a name.
fn short_name(index: usize, fighter: &CareerFighter) -> String {
    if fighter.name.is_empty() {
        tr!("ranked-unnamed", number = index + 1)
    } else {
        stage_name(&fighter.name)
    }
}

/// The duties a fighter may be given from the roster: alternate, train, rest, and
/// alternate or fight every week in each colosseum of the club's continent, and of
/// `here`, the one the fighter is on; one elsewhere is given from the world map.
fn duties(state: &GameState, here: Continent, data: &DesignData) -> Vec<Duty> {
    let home = (0..)
        .map(ColosseumId)
        .zip(&data.world.colosseums)
        .filter(|(_, c)| c.continent == state.continent || c.continent == here)
        .flat_map(|(id, _)| [Duty::Alternate(id), Duty::Fight(id)]);
    [Duty::Auto, Duty::Train, Duty::Rest]
        .into_iter()
        .chain(home)
        .collect()
}

/// One fighter's card, with its `orders` to change and, if it is `apart` from them,
/// its week (`plan`) marked as an exception, and as `unpaid` if the money falls short;
/// true when its name is clicked, to open its sheet.
fn fighter_card(
    ui: &mut egui::Ui,
    index: usize,
    fighter: &CareerFighter,
    (plan, orders, apart, unpaid): (&WeekPlan, &mut Orders, bool, bool),
    state: &GameState,
    data: &DesignData,
) -> bool {
    let mut open = false;
    egui::Frame::group(ui.style())
        .fill(ui.visuals().extreme_bg_color)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Wrapped: a large interface leaves a card too narrow for its whole name line.
            ui.horizontal_wrapped(|ui| {
                let name = egui::RichText::new(short_name(index, fighter)).strong();
                open = ui.link(name.color(theme::BRONZE)).clicked();
                wrapped_chip(ui, Icon::Class, class_name(fighter, data));
                let fame = tr!("roster-fame-chip", fame = fighter.fame.value());
                wrapped_chip(ui, Icon::Fame, fame).on_hover_text(tr!("roster-fame-hint"));
                // Each on one line, to the next row rather than cut in two.
                let record = egui::RichText::new(record_text(fighter.record)).weak();
                ui.add(egui::Label::new(record).extend());
                let age = tr!("roster-age-years", age = fighter.age);
                ui.add(egui::Label::new(egui::RichText::new(age).weak()).extend());
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                portrait::show(ui, fighter, plan.loadout, (Shot::Whole, PORTRAIT));
                ui.vertical(|ui| {
                    bars(ui, index, fighter);
                    ui.add_space(2.0);
                    health_chips(ui, fighter, state, data);
                });
            });
            ui.horizontal(|ui| {
                ui.label(tr!("roster-orders"))
                    .on_hover_text(tr!("roster-orders-hint"));
                egui::ComboBox::from_id_salt(("orders", index))
                    .selected_text(duty_name(orders.activity, data))
                    .show_ui(ui, |ui| {
                        for duty in duties(state, super::here(fighter, state), data) {
                            let name = duty_name(duty, data);
                            ui.selectable_value(&mut orders.activity, duty, name);
                        }
                    });
            });
            title_boxes(ui, index, orders, state, data);
            week_chips(ui, fighter, plan, (apart, unpaid), (state, data));
        });
    open
}

/// A box per title the club's fighter `index` holds, with its deadline: ticked, it
/// defends its titles in time; unticked, it lets them go (`Orders::forfeit`).
fn title_boxes(
    ui: &mut egui::Ui,
    index: usize,
    orders: &mut Orders,
    state: &GameState,
    data: &DesignData,
) {
    for (colosseum, rules) in state.colosseums.iter().zip(&data.world.colosseums) {
        if colosseum.champion != Some(Contender::Club(index)) {
            continue;
        }
        let deadline = colosseum.defense_deadline(&data.world);
        let text = tr!(
            "roster-defend",
            place = colosseum_rules_name(rules),
            week = date_in_sentence(deadline, data),
            left = deadline.saturating_sub(state.week)
        );
        let mut defend = !orders.forfeit;
        ui.checkbox(&mut defend, text)
            .on_hover_text(tr!("roster-defend-hint"));
        orders.forfeit = !defend;
    }
}

/// Form and morale as bars, from red when empty through bronze to green when full.
fn bars(ui: &mut egui::Ui, index: usize, fighter: &CareerFighter) {
    let form = fighter.form.value();
    let morale = fighter.morale.value();
    egui::Grid::new(("roster-bars", index)).show(ui, |ui| {
        for (name, value, max) in [
            (tr!("roster-form"), form, Form::MAX),
            (tr!("roster-morale"), morale, Morale::MAX),
        ] {
            ui.label(name);
            meter_sized(ui, BAR_WIDTH, value, max, level_color(value, max), None);
            ui.label(value.to_string());
            ui.end_row();
        }
    });
}

/// Red for none of `max`, bronze for half, green for all, blended in between.
fn level_color(value: u32, max: u32) -> egui::Color32 {
    let share = fraction(value, max);
    if share < 0.5 {
        blend(theme::BLOOD, theme::BRONZE, share * 2.0)
    } else {
        blend(theme::BRONZE, theme::LAUREL, share * 2.0 - 1.0)
    }
}

/// `from` moved by `t`, from 0 to 1, toward `to`.
fn blend(from: egui::Color32, to: egui::Color32, t: f32) -> egui::Color32 {
    let channel = |a: u8, b: u8| {
        let value = f32::from(a) + (f32::from(b) - f32::from(a)) * t;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a value between two u8"
        )]
        let value = value.round() as u8;
        value
    };
    egui::Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}

/// Its health as tags: each injury healing in red, each after-effect plain, an
/// illness in bronze, or "En forme" in green; and whether it is too new to be sold.
fn health_chips(ui: &mut egui::Ui, fighter: &CareerFighter, state: &GameState, data: &DesignData) {
    ui.horizontal_wrapped(|ui| {
        let mut fit = true;
        for &injury in &fighter.injuries {
            fit &= injury.is_permanent();
            let text = injury_text(injury, fighter.dominant_hand);
            wrapped_chip(ui, injury_icon(injury), text).on_hover_text(injury_effect(
                injury,
                fighter.dominant_hand,
                data,
            ));
        }
        if let Some(illness) = fighter.illness {
            fit = false;
            wrapped_chip(ui, Icon::Illness, illness_text(illness))
                .on_hover_text(illness_effect(illness, data));
        }
        if fit {
            wrapped_chip(ui, Icon::Fit, tr!("roster-fit"));
        }
        if let Some(unsellable) = unsellable_text(fighter, state, data) {
            wrapped_chip(ui, Icon::Recent, tr!("roster-recent")).on_hover_text(unsellable);
        }
    });
}

/// Its week as tags: the continent it is on, away from home, or on its way to the club
/// it just joined; the activity, in red for a fight, the loadout and its ease with it,
/// care, the armour left, whether the week is `apart` from its orders and whether the
/// money will not pay for it (`unpaid`).
fn week_chips(
    ui: &mut egui::Ui,
    fighter: &CareerFighter,
    plan: &WeekPlan,
    (apart, unpaid): (bool, bool),
    (state, data): (&GameState, &DesignData),
) {
    ui.horizontal_wrapped(|ui| {
        let here = super::here(fighter, state);
        if fighter.homebound {
            let text = tr!(
                "roster-homebound",
                continent = continent_name(state.continent)
            );
            wrapped_chip(ui, Icon::Origin, text).on_hover_text(tr!("roster-homebound-hint"));
        } else if here != state.continent {
            let text = tr!("roster-away", continent = continent_name(here));
            wrapped_chip(ui, Icon::Origin, text).on_hover_text(tr!("roster-away-hint"));
        }
        let icon = match plan.activity {
            Activity::Rest => Icon::Rest,
            Activity::Train => Icon::Train,
            Activity::Travel(_) => Icon::Origin,
            _ => Icon::Fight,
        };

        wrapped_chip(ui, icon, activity_name(plan.activity, data));
        let loadout = tr!(
            "roster-loadout",
            loadout = loadout_name(fighter, plan.loadout, data),
            ease = fighter.ease_with(plan.loadout)
        );
        wrapped_chip(ui, Icon::Loadout, loadout).on_hover_text(tr!("roster-ease-hint"));
        if plan.care {
            wrapped_chip(ui, Icon::Care, tr!("roster-care"));
        }
        if plan.refused.armour {
            wrapped_chip(ui, Icon::NoArmour, tr!("roster-no-armour"));
        }
        if apart {
            wrapped_chip(ui, Icon::Exception, tr!("roster-exception"))
                .on_hover_text(tr!("roster-exception-hint"));
        }
        if unpaid {
            wrapped_chip(ui, Icon::Unpaid, tr!("roster-unpaid"))
                .on_hover_text(tr!("roster-unpaid-hint"));
        }
    });
}

/// The fighters no longer in activity, folded: dead, retired, sold or released;
/// returns the one whose name is clicked.
fn former(ui: &mut egui::Ui, state: &GameState, data: &DesignData) -> Option<usize> {
    let gone: Vec<_> = state
        .fighters
        .iter()
        .enumerate()
        .filter(|(_, f)| f.status != Status::Active)
        .collect();
    if gone.is_empty() {
        return None;
    }
    let mut open = None;
    let title = tr!("roster-former", count = gone.len());
    egui::CollapsingHeader::new(title)
        .id_salt("roster-former")
        .show(ui, |ui| {
            egui::Grid::new("roster-former")
                .striped(true)
                .show(ui, |ui| {
                    for (i, f) in gone {
                        if ui.link(short_name(i, f)).clicked() {
                            open = Some(i);
                        }
                        ui.label(egui::RichText::new(class_name(f, data)).weak());
                        chip(ui, condition_icon(f), condition_text(f));
                        ui.label(record_text(f.record));
                        ui.end_row();
                    }
                });
        });
    open
}

/// The icon of `condition_text`: how its career ended, or its health.
fn condition_icon(fighter: &CareerFighter) -> Icon {
    match fighter.status {
        Status::Dead => Icon::Dead,
        Status::Retired => Icon::Retired,
        Status::Sold => Icon::Purse,
        Status::Released => Icon::Released,
        Status::Active if !fighter.injuries.iter().all(Injury::is_permanent) => Icon::Wound,
        Status::Active if fighter.illness.is_some() => Icon::Illness,
        Status::Active => Icon::Fit,
    }
}
