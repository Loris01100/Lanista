//! What needs the player's attention before the week: the menu's alerts and what holds the week
//! back.

use lanista_core::colosseum::Contender;
use lanista_core::fighter::career::{Status, badly_hurt_or_ill};
use lanista_core::fighter::illness::IllnessLevel;
use lanista_core::fighter::injury::Severity;
use lanista_core::market::Move;
use macroquad::prelude::*;

use super::{ClubScreen, View};
use crate::lang::tr;
use crate::texts::{
    building_name, club_name, colosseum_rules_name, date_in_sentence, fighter_name, illness_text,
    injury_text,
};

impl ClubScreen {
    /// What the player may not mean to play the week with, each with the view where
    /// the player acts on it: a fighter badly hurt or ill who fights, a contract that
    /// ends with the week and is not being renewed.
    pub(super) fn blockers(&self) -> Vec<(String, View)> {
        let mut blockers = Vec::new();
        for (i, f) in self.state.fighters.iter().enumerate() {
            if f.status != Status::Active {
                continue;
            }
            let name = fighter_name(i, f, &self.data);
            let fights = self
                .decisions
                .plans
                .get(i)
                .is_some_and(|p| p.activity.fights());
            if fights && badly_hurt_or_ill(f) {
                blockers.push((tr!("blocker-hurt", fighter = name.as_str()), View::Sheet(i)));
            }
            let renewed = self
                .decisions
                .moves
                .iter()
                .any(|m| matches!(m, Move::Renew(r, _) if *r == i));
            if !renewed && self.state.contract_ends_this_week(i, &self.data) {
                blockers.push((
                    tr!("blocker-contract", fighter = name.as_str()),
                    View::Market,
                ));
            }
        }
        blockers
    }

    /// Which of the club's fighters the money will not pay the week of, as decided
    /// (`GameState::unpaid`).
    pub(super) fn unpaid(&self) -> Vec<bool> {
        self.state
            .unpaid(&self.decisions.plans, &self.decisions.ludus, &self.data)
    }

    /// What needs the player's attention before the week, each with the view where
    /// the player acts on it.
    pub(super) fn alerts(&self) -> Vec<(String, View)> {
        let mut alerts = Vec::new();
        if self.state.money < 0 {
            alerts.push((tr!("alert-debts", money = self.state.money), View::Market));
        }
        let unpaid = self.unpaid();
        for (i, f) in self.state.fighters.iter().enumerate() {
            if f.status != Status::Active {
                continue;
            }
            let name = fighter_name(i, f, &self.data);
            if unpaid[i] {
                let text = tr!("alert-unpaid", fighter = name.as_str());
                alerts.push((text, View::Sheet(i)));
            }
            for injury in &f.injuries {
                if matches!(injury.severity, Severity::Medium | Severity::Severe) {
                    let injury = injury_text(*injury, f.dominant_hand);
                    let text = tr!("alert-injury", fighter = name.as_str(), injury = injury);
                    alerts.push((text, View::Sheet(i)));
                }
            }
            if let Some(illness) = f.illness.filter(|i| i.level != IllnessLevel::Mild) {
                let text = tr!(
                    "labelled",
                    label = name.as_str(),
                    text = illness_text(illness)
                );
                alerts.push((text, View::Sheet(i)));
            }
            if f.form.value() < lanista_core::fighter::career::REST_BELOW_FORM {
                let text = tr!(
                    "alert-tired",
                    fighter = name.as_str(),
                    form = f.form.value()
                );
                alerts.push((text, View::Sheet(i)));
            }
        }
        for (colosseum, rules) in self
            .state
            .colosseums
            .iter()
            .zip(&self.data.world.colosseums)
        {
            if let Some(Contender::Club(i)) = colosseum.champion
                && let Some(f) = self.state.fighters.get(i)
            {
                let forfeit = self.decisions.orders.get(i).is_some_and(|o| o.forfeit);
                let text = tr!(
                    if forfeit {
                        "alert-title-forfeit"
                    } else {
                        "alert-title-defense"
                    },
                    fighter = fighter_name(i, f, &self.data),
                    place = colosseum_rules_name(rules),
                    week =
                        date_in_sentence(colosseum.defense_deadline(&self.data.world), &self.data)
                );
                alerts.push((text, View::Sheet(i)));
            }
        }
        for offer in &self.state.sale_offers {
            if let Some(f) = self.state.fighters.get(offer.fighter) {
                let text = tr!(
                    "alert-sale-offer",
                    club = club_name(offer.rival, &self.state),
                    fighter = fighter_name(offer.fighter, f, &self.data),
                    price = offer.price
                );
                alerts.push((text, View::Market));
            }
        }
        let rivalry = &self.data.world.relations.rivalry;
        for (&club, relation) in &self.state.relations {
            if let Some(week) = relation.rival_since {
                let text = tr!(
                    "alert-rival",
                    club = club_name(club, &self.state),
                    since = date_in_sentence(week, &self.data),
                    receipts = rivalry.receipts_percent,
                    fame = rivalry.fame
                );
                alerts.push((text, View::Rival(club)));
            }
        }
        alerts.extend(self.built_alerts());
        if self.state.active_fighters() == 0 {
            alerts.push((tr!("alert-no-fighter"), View::Market));
        }
        alerts
    }

    /// The constructions finished last week, on the ludus.
    fn built_alerts(&self) -> Vec<(String, View)> {
        let last = self.state.journal.last.iter();
        let built = last.flat_map(|w| &w.summary.built);
        built
            .filter_map(|&plot| {
                let site = self.state.ludus.plots.get(plot).copied().flatten()?;
                let text = tr!(
                    "alert-built",
                    building = building_name(site.building, &self.data),
                    plot = plot + 1
                );
                Some((text, View::Ludus))
            })
            .collect()
    }
}
