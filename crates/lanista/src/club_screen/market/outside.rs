//! The sheet of a fighter out of the club, its standings and the comparison with the
//! club's fighters.

use lanista_core::colosseum::{ColosseumId, Contender};
use lanista_core::design_data::DesignData;
use lanista_core::fighter::career::{CareerFighter, Status};
use lanista_core::market::{Move, Target, stat_ranges};
use lanista_core::staff::Scouting;
use lanista_core::state::GameState;
use reesch::egui;

use super::{estimate, observe_label, observed_text, terms_button, toggle};
use crate::club_screen::colosseums::not_ranked;
use crate::club_screen::{ClubScreen, View, face_row, half_bar};
use crate::lang::tr;
use crate::texts::{
    club_name, colosseum_name, fighter_name, free_agent_name, range_texts, rival_fighter_name,
    stat_names,
};
use crate::theme::{self};

impl ClubScreen {
    /// What the club sees of a free agent or a rival club's fighter: its sheet as the
    /// recruiter sees it, or whole for a starter, then its club, how long it was
    /// observed, the comparison with one of the club's, its standing in each colosseum,
    /// and the market moves it allows, or « Choisir » for a starter.
    pub(in crate::club_screen) fn outside(&mut self, ui: &mut egui::Ui, target: Target) {
        let data = &self.data;
        let state = &self.state;
        let (Some(f), name) = (match target {
            Target::FreeAgent(a) => (state.free_agents.get(a), String::new()),
            Target::Rival(id) => (state.rival_fighter(id), rival_fighter_name(id, state, data)),
        }) else {
            return;
        };
        let name = match target {
            Target::FreeAgent(a) => free_agent_name(a, f, data),
            Target::Rival(_) => name,
        };
        let scouting = state.scouting(data);
        let starter = match target {
            Target::FreeAgent(a) => state.starters.contains(&a).then_some(a),
            Target::Rival(_) => None,
        };
        let seen = (
            crate::club_screen::best_stats(state),
            starter.is_none().then_some(&scouting),
        );
        let mut goto = None;
        let mut picked = None;
        let mut draft = None;
        let mut compared = self.compared;
        let mut terms_draft = self.terms_draft;
        let mut moves = std::mem::take(&mut self.decisions.moves);
        let left = |ui: &mut egui::Ui| crate::club_screen::sheet(ui, &name, f, seen, data);
        crate::club_screen::side_by_side(ui, left, |ui| {
            if let Some(a) = starter {
                ui.label(tr!("starter-text"));
                ui.horizontal(|ui| {
                    if ui.button(tr!("starter-pick")).clicked() {
                        picked = Some(a);
                    }
                    if ui.button(tr!("starter-back")).clicked() {
                        goto = Some(View::Menu);
                    }
                });
                return;
            }
            if let Target::Rival(id) = target
                && ui
                    .link(tr!("outside-club", club = club_name(id.club, state)))
                    .clicked()
            {
                goto = Some(View::Rival(id.club));
            }
            ui.label(observed_text(f));
            ui.add_space(8.0);
            comparison(ui, &mut compared, f, (state, &scouting), data);
            let contender = match target {
                Target::FreeAgent(a) => Contender::FreeAgent(a),
                Target::Rival(id) => Contender::Rival(id),
            };
            ui.add_space(8.0);
            self.outside_standings(ui, contender);
            ui.add_space(8.0);
            let moves = &mut moves;
            if f.status == Status::Active {
                ui.horizontal(|ui| {
                    toggle(ui, moves, Move::Observe(target), &observe_label(f), true);
                    match target {
                        Target::FreeAgent(a) => {
                            let sign = Move::Sign(a, GameState::asked_terms(f, data));
                            let allowed = state.may_move(sign, data);
                            if let Some(m) = terms_button(ui, moves, sign, &tr!("sign"), allowed) {
                                terms_draft = Some(m);
                            }
                        }
                        Target::Rival(id) => {
                            let estimate = estimate(f, data);
                            ui.label(tr!("estimated-value-of", value = estimate));
                            if ui.button(tr!("negotiate")).clicked() {
                                draft = Some((id, estimate));
                            }
                        }
                    }
                });
            }
        });
        self.compared = compared;
        self.terms_draft = terms_draft;
        self.decisions.moves = moves;
        if let Some(a) = picked {
            self.pick_starter(a);
            return;
        }
        if let Some(draft) = draft {
            self.offer_draft = Some(draft);
            self.go_to(View::Market);
        } else if let Some(view) = goto {
            self.go_to(view);
        }
    }
}

impl ClubScreen {
    /// Where `contender`, out of the club, stands in each colosseum of the club's
    /// continent, and abroad where it is ranked.
    pub(super) fn outside_standings(&self, ui: &mut egui::Ui, contender: Contender) {
        let data = &self.data;
        ui.strong(tr!("view-colosseums"));
        let mut ranked = false;
        let not_ranked = not_ranked();
        for (c, standing) in (0..).zip(self.standings(contender)) {
            let id = ColosseumId(c);
            let home = data
                .world
                .colosseum(id)
                .is_some_and(|r| r.continent == self.state.continent);
            // Abroad, only where it is ranked.
            if home || standing != not_ranked {
                ranked = true;
                ui.label(tr!(
                    "labelled",
                    label = colosseum_name(id, data),
                    text = standing
                ));
            }
        }
        if !ranked {
            ui.label(not_ranked);
        }
    }
}

/// A list to pick one of the club's fighters in activity, then its trained stats face to
/// face with what the recruiter sees of `outsider`: a bar to the middle of each range.
fn comparison(
    ui: &mut egui::Ui,
    compared: &mut Option<usize>,
    outsider: &CareerFighter,
    (state, scouting): (&GameState, &Scouting),
    data: &DesignData,
) {
    let names: Vec<_> = (0..)
        .zip(&state.fighters)
        .filter(|(_, f)| f.status == Status::Active)
        .map(|(i, f)| (i, fighter_name(i, f, data)))
        .collect();
    let shown = names
        .iter()
        .find(|(i, _)| Some(*i) == *compared)
        .map_or_else(|| tr!("compare-none"), |(_, name)| name.clone());
    egui::ComboBox::from_label(tr!("compare-with"))
        .selected_text(shown)
        .show_ui(ui, |ui| {
            ui.selectable_value(compared, None, tr!("compare-none"));
            for (i, name) in &names {
                ui.selectable_value(compared, Some(*i), name.as_str());
            }
        });
    let Some(mine) = compared
        .and_then(|i| state.fighters.get(i))
        .filter(|f| f.status == Status::Active)
    else {
        return;
    };
    let middles = stat_ranges(outsider, &data.economy.market, scouting)
        .map(|seen| seen.map_or(0, |(low, high)| low.midpoint(high)));
    let plain = ui.visuals().widgets.active.bg_fill;
    for (((name, mine), theirs), seen) in stat_names()
        .iter()
        .zip(mine.stats.to_array())
        .zip(middles)
        .zip(range_texts(outsider, scouting, data))
    {
        let max = mine.max(theirs);
        face_row(
            ui,
            |ui| {
                ui.label(mine.to_string());
                half_bar(ui, mine, max, theme::BRONZE, true);
            },
            name,
            |ui| {
                half_bar(ui, theirs, max, plain, false);
                ui.label(seen);
            },
        );
    }
}
