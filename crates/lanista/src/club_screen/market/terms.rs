//! The window negotiating a signing or a renewal.

use lanista_core::economy::Terms;
use lanista_core::market::Move;
use lanista_core::state::GameState;
use reesch::egui;

use super::same_fighter;
use crate::club_screen::ClubScreen;
use crate::lang::tr;
use crate::texts::{class_name, fighter_name, free_agent_name, record_text, terms_text};
use crate::theme::{self};

impl ClubScreen {
    /// The window laid over the screen while `terms_draft` is set, to negotiate a
    /// signing or a renewal: the fighter, what it asks, the terms offered, how it takes
    /// them and what they cost, then the offer to make, withdraw or leave.
    pub(in crate::club_screen) fn terms_window(&mut self, ctx: &egui::Context) {
        let Some(draft) = self.terms_draft else {
            return;
        };
        let data = &self.data;
        let state = &self.state;
        let (fighter, name) = match draft {
            Move::Sign(a, _) => {
                let f = state.free_agents.get(a);
                (f, f.map(|f| free_agent_name(a, f, data)))
            }
            Move::Renew(i, _) => {
                let f = state.fighters.get(i);
                (f, f.map(|f| fighter_name(i, f, data)))
            }
            _ => (None, None),
        };
        let (Some(f), Some(name), Move::Sign(_, mut terms) | Move::Renew(_, mut terms)) =
            (fighter, name, draft)
        else {
            self.terms_draft = None;
            return;
        };
        let rules = &data.economy.contracts;
        let asked = GameState::asked_terms(f, data);
        let moves = &mut self.decisions.moves;
        let chosen = moves.iter().position(|&m| same_fighter(m, draft));
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("terms")).show(ctx, |ui| {
            ui.set_width(TERMS_WIDTH);
            ui.heading(tr!("contract-title", fighter = name));
            ui.label(tr!(
                "contract-profile",
                class = class_name(f, data),
                age = f.age,
                record = record_text(f.record),
                morale = f.morale.value()
            ));
            ui.label(tr!("contract-asks", terms = terms_text(asked)));
            ui.separator();
            let top = asked.wage.saturating_mul(2).max(terms.wage);
            egui::Grid::new("terms").num_columns(2).show(ui, |ui| {
                ui.label(tr!("terms-wage"));
                ui.add(egui::Slider::new(&mut terms.wage, 1..=top));
                ui.end_row();
                ui.label(tr!("terms-bonus"));
                let top = asked.wage.saturating_mul(4).max(terms.win_bonus);
                ui.add(egui::Slider::new(&mut terms.win_bonus, 0..=top));
                ui.end_row();
                ui.label(tr!("terms-seasons"));
                ui.add(egui::Slider::new(&mut terms.seasons, 1..=rules.max_seasons));
                ui.end_row();
            });
            ui.label(egui::RichText::new(tr!("terms-hint")).small().weak());
            ui.separator();
            let worth = rules.worth(f, terms);
            let season = u64::from(data.calendar.season_weeks());
            ui.label(tr!(
                "contract-worth",
                worth = worth,
                season = worth.saturating_mul(season)
            ));
            let off = state.wage_off(f, data);
            let least = u64::from(rules.least_wage(f, (&data.economy.market, off)));
            // How the fighter takes the terms; below `renewal_morale`, it renews on none.
            let unhappy =
                matches!(draft, Move::Renew(..)) && f.morale.value() < rules.renewal_morale;
            let (key, color) = if unhappy {
                ("unhappy", theme::BLOOD)
            } else if worth >= least {
                ("signs", theme::LAUREL)
            } else if worth * 10 >= least * 9 {
                ("hesitates", theme::BRONZE)
            } else {
                ("refuses", theme::BLOOD)
            };
            ui.colored_label(color, tr!("contract-mood", mood = key));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let offer = with_terms(draft, terms);
                if ui.button(tr!("contract-propose")).clicked() {
                    match chosen {
                        Some(k) => moves[k] = offer,
                        None => moves.push(offer),
                    }
                    close = true;
                }
                if let Some(k) = chosen
                    && ui.button(tr!("contract-withdraw")).clicked()
                {
                    moves.remove(k);
                    close = true;
                }
                close |= ui.button(tr!("cancel")).clicked();
            });
        });
        self.terms_draft = (!close && !modal.should_close()).then_some(with_terms(draft, terms));
    }
}

/// `m`, a signing or a renewal, on `terms`.
fn with_terms(m: Move, terms: Terms) -> Move {
    match m {
        Move::Sign(a, _) => Move::Sign(a, terms),
        Move::Renew(i, _) => Move::Renew(i, terms),
        other => other,
    }
}

/// The negotiation window's width.
const TERMS_WIDTH: f32 = 420.0;
