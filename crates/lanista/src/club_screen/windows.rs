//! The windows laid over the screen: the game and its save slots, no fighter, the week held
//! back, the starters.

use lanista_core::fighter::career::Status;
use lanista_core::market::{Move, Target};
use macroquad::prelude::*;
use reesch::egui;

use super::{ClubScreen, GAME_WIDTH, Held, View};
use crate::lang::tr;
use crate::texts::free_agent_name;
use crate::title_screen::slot_text;

impl ClubScreen {
    /// The game's window over the screen while `game_open`: each save slot with
    /// « Sauvegarder », saving over a game once the player confirms it, then « Menu
    /// principal »; returns whether to go back to the main menu.
    pub(super) fn game_window(&mut self, ui: &egui::Context) -> bool {
        if !self.game_open {
            return false;
        }
        let mut leave = false;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("game")).show(ui, |ui| {
            ui.set_width(GAME_WIDTH);
            ui.heading(tr!("game"));
            if self.saves.is_some() {
                self.save_slots(ui);
                ui.separator();
            }
            ui.horizontal(|ui| {
                leave = ui.button(tr!("main-menu")).clicked();
                close = ui.button(tr!("close")).clicked();
            });
        });
        if close || modal.should_close() {
            self.game_open = false;
            self.confirm = None;
        }
        leave
    }

    /// Whether the week can be played: the club has an active fighter, or signs or buys
    /// one this week (the market answers at the week's end).
    pub(super) fn can_play(&self) -> bool {
        self.state
            .fighters
            .iter()
            .any(|f| f.status == Status::Active)
            || self
                .decisions
                .moves
                .iter()
                .any(|m| matches!(m, Move::Sign(..) | Move::Offer(..)))
    }

    /// The window over the screen while `held` is `Held::NoFighter`: the club has no fighter, the
    /// week waits for one from the market.
    pub(super) fn no_fighter_window(&mut self, ui: &egui::Context) {
        if self.held != Some(Held::NoFighter) {
            return;
        }
        let mut market = false;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("no-fighter")).show(ui, |ui| {
            ui.set_width(GAME_WIDTH);
            ui.heading(tr!("no-fighter-title"));
            ui.label(tr!("no-fighter-text"));
            ui.horizontal(|ui| {
                market = ui.button(tr!("no-fighter-market")).clicked();
                close = ui.button(tr!("close")).clicked();
            });
        });
        if market {
            self.go_to(View::Market);
        }
        if market || close || modal.should_close() {
            self.held = None;
        }
    }

    /// The window over the screen while `held` is `Held::Blockers`, listing the `blockers`, each
    /// a link to where it is settled. Returns whether the player plays the week anyway.
    pub(super) fn blockers_window(&mut self, ui: &egui::Context) -> bool {
        if self.held != Some(Held::Blockers) {
            return false;
        }
        let (mut play, mut close, mut goto) = (false, false, None);
        let blockers = self.blockers();
        let modal = egui::Modal::new(egui::Id::new("blockers")).show(ui, |ui| {
            ui.set_width(GAME_WIDTH);
            ui.heading(tr!("blocker-title"));
            for (text, view) in blockers {
                if ui.link(text).clicked() {
                    goto = Some(view);
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                play = ui.button(tr!("blocker-play")).clicked();
                close = ui.button(tr!("cancel")).clicked();
            });
        });
        if let Some(view) = goto {
            self.go_to(view);
        }
        if play || close || goto.is_some() || modal.should_close() {
            self.held = None;
        }
        play
    }

    /// The window over the screen while the club has its first fighter to pick among
    /// the starters, one of each class; the others go back to the market. A starter's
    /// name opens its whole sheet, over which the window waits.
    pub(super) fn starter_window(&mut self, ui: &egui::Context) {
        let open = |a| self.view == View::Outside(Target::FreeAgent(a));
        if self.state.starters.is_empty() || self.state.starters.iter().any(|&a| open(a)) {
            return;
        }
        let (mut picked, mut opened) = (None, None);
        egui::Modal::new(egui::Id::new("starters")).show(ui, |ui| {
            ui.heading(tr!("starter-title"));
            ui.label(tr!("starter-text"));
            ui.add_space(6.0);
            let (state, data) = (&self.state, &self.data);
            egui::Grid::new("starter grid")
                .striped(true)
                .spacing([18.0, 6.0])
                .show(ui, |ui| {
                    ui.strong(tr!("roster-fighter"));
                    ui.strong(tr!("roster-age"));
                    ui.strong(tr!("market-asked-wage"));
                    ui.end_row();
                    for &a in &state.starters {
                        let f = &state.free_agents[a];
                        let name = ui.link(free_agent_name(a, f, data));
                        if name.on_hover_text(tr!("starter-sheet")).clicked() {
                            opened = Some(a);
                        }
                        ui.label(f.age.to_string());
                        let wage = data.economy.contracts.asked_wage(f, &data.economy.market);
                        ui.label(tr!("wage", wage = wage));
                        if ui.button(tr!("starter-pick")).clicked() {
                            picked = Some(a);
                        }
                        ui.end_row();
                    }
                });
        });
        if let Some(a) = picked {
            self.pick_starter(a);
        } else if let Some(a) = opened {
            self.go_to(View::Outside(Target::FreeAgent(a)));
        }
    }

    /// Signs starter `a` as the club's first fighter and opens its sheet.
    pub(super) fn pick_starter(&mut self, a: usize) {
        self.state.pick_starter(a, &self.data);
        self.decisions = self.state.suggested_decisions(&self.data);
        self.read_journal();
        self.go_to(View::Sheet(self.state.fighters.len() - 1));
    }

    /// Each save slot with « Sauvegarder », or the question before saving over one.
    fn save_slots(&mut self, ui: &mut egui::Ui) {
        if let Some(slot) = self.confirm {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                tr!(
                    "confirm-overwrite",
                    slot = slot + 1,
                    game = slot_text(&self.slots[slot], &self.data)
                ),
            );
            ui.horizontal(|ui| {
                if ui.button(tr!("confirm")).clicked() {
                    self.save_slot(slot);
                }
                if ui.button(tr!("cancel")).clicked() {
                    self.confirm = None;
                }
            });
            return;
        }
        let mut chosen = None;
        for (i, slot) in self.slots.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.button(tr!("menu-save")).clicked() {
                    chosen = Some(i);
                }
                ui.label(tr!(
                    "save-slot",
                    slot = i + 1,
                    game = slot_text(slot, &self.data)
                ));
            });
        }
        if let Some(slot) = chosen {
            self.ask(slot);
        }
    }
}
