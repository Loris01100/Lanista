//! What a fighter remembers and feels: its ties to clubs, the traits it earns,
//! its grudges and its morale.

use super::{Activity, CareerFighter, Status};
use crate::combat::ArenaKind;
use crate::design_data::FighterRules;
use crate::fighter::fame::FightResult;
use crate::fighter::form::Form;
use crate::fighter::injury::Injury;
use crate::fighter::morale::{Morale, MoraleEvent};
use crate::fighter::percent_of;
use crate::fighter::traits::{Trait, TraitRules};
use crate::names::FighterName;
use crate::relations::{Club, MAX_SCORE, Tie, TieRules};

impl CareerFighter {
    /// Its tie with `club`, 0 if it has none.
    #[must_use]
    pub fn tie(&self, club: Club) -> i32 {
        self.ties
            .iter()
            .find(|t| t.club == club)
            .map_or(0, |t| t.score)
    }

    /// Moves its tie with `club` by `points`, within bounds.
    pub fn change_tie(&mut self, club: Club, points: i32) {
        match self.ties.iter_mut().find(|t| t.club == club) {
            Some(tie) => tie.score = (tie.score + points).clamp(-MAX_SCORE, MAX_SCORE),
            None => self.ties.push(Tie {
                club,
                score: points.clamp(-MAX_SCORE, MAX_SCORE),
            }),
        }
        self.ties.retain(|t| t.score != 0);
    }

    /// A week goes by in `club` (`None` for a free agent): its tie with it grows
    /// `weekly` points, the others come back `decay` points towards 0.
    pub fn tie_week(&mut self, club: Option<Club>, rules: &TieRules) {
        let decay = i32::try_from(rules.decay).unwrap_or(MAX_SCORE);
        for tie in self.ties.iter_mut().filter(|t| Some(t.club) != club) {
            tie.score -= tie.score.signum() * decay.min(tie.score.abs());
        }
        self.ties.retain(|t| t.score != 0);
        if let Some(club) = club {
            self.change_tie(club, i32::try_from(rules.weekly).unwrap_or(MAX_SCORE));
        }
    }

    /// Its weeks of training, or of rest it did not need (in full form, healthy), in a
    /// row after one of `activity`, anything else ending them: a workaholic at
    /// `earned_trainings` trainings in a row, a nonchalant at `earned_rests` rests.
    pub(super) fn keep_routine(&mut self, activity: Activity, traits: &TraitRules) {
        let healthy = self.illness.is_none() && self.injuries.iter().all(Injury::is_permanent);
        let idle = activity == Activity::Rest && self.form == Form::full() && healthy;
        self.routine = match self.routine {
            _ if activity != Activity::Train && !idle => None,
            Some((last, n)) if last == activity => Some((activity, n + 1)),
            _ => Some((activity, 1)),
        };
        match self.routine {
            Some((Activity::Train, n)) if n >= traits.workaholic.earned_trainings => {
                self.earn(Trait::Workaholic);
            }
            Some((Activity::Rest, n)) if n >= traits.nonchalant.earned_rests => {
                self.earn(Trait::Nonchalant);
            }
            _ => {}
        }
    }

    /// What a fight in a colosseum of `prestige`, for a title or not, does to a
    /// survivor: on a great stage, one more toward turning vain at `earned_stages`; and
    /// to a vain one's morale: lifted on a great stage, lowered on a small one.
    pub fn on_stage(&mut self, prestige: u32, title: bool, rules: &FighterRules) {
        if self.status == Status::Dead {
            return;
        }
        let vain = &rules.traits.vain;
        let great = title || prestige >= vain.great_prestige;
        if great {
            self.great_stages += 1;
            if self.great_stages >= vain.earned_stages {
                self.earn(Trait::Vain);
            }
        }
        if !self.has(Trait::Vain) {
            return;
        }
        if great {
            self.feel(MoraleEvent::Lifted(vain.great_morale), rules);
        } else if prestige <= vain.small_prestige {
            self.feel(MoraleEvent::Lowered(vain.small_morale), rules);
        }
    }

    /// What a duel against `opponent` on the floor of `kind`, ended with `result`, leaves:
    /// a spiteful fighter a grudge or one settled, a superstitious one its lucky floor at
    /// its first win; and the traits earned (see [`TraitRules`](crate::fighter::traits::TraitRules)):
    /// spiteful after `earned_defeats` defeats by the same fighter, superstitious after
    /// `earned_wins` duels won in a row on the same floor, which becomes its lucky one, a
    /// pack leader at `earned_wins` wins in its career.
    pub(super) fn remember(
        &mut self,
        opponent: &Self,
        kind: ArenaKind,
        result: FightResult,
        rules: &FighterRules,
    ) {
        self.remember_all(&[(opponent.id, &opponent.name)], kind, result, rules);
    }

    /// As [`CareerFighter::remember`], against all of `opponents` at once, by `id` and
    /// name: those it beat, or those it lost to.
    fn remember_all(
        &mut self,
        opponents: &[(u64, &FighterName)],
        kind: ArenaKind,
        result: FightResult,
        rules: &FighterRules,
    ) {
        let traits = &rules.traits;
        let won = result == FightResult::Won;
        for &(id, name) in opponents.iter().filter(|&&(id, _)| id != 0) {
            if won {
                self.grudges.retain(|&(g, _)| g != id);
            } else if matches!(result, FightResult::Lost | FightResult::GaveUp) {
                if !self.has(Trait::Spiteful) {
                    self.defeats_by.push(id);
                    let defeats = self.defeats_by.iter().filter(|&&d| d == id).count();
                    let earned =
                        usize::try_from(traits.spiteful.earned_defeats).unwrap_or(usize::MAX);
                    if defeats >= earned && self.earn(Trait::Spiteful) {
                        self.defeats_by.clear();
                    }
                }
                if self.has(Trait::Spiteful) && !self.bears_grudge(id) {
                    self.grudges.push((id, name.clone()));
                }
            }
        }
        self.win_streak = match self.win_streak {
            Some((floor, n)) if won && floor == kind => Some((kind, n + 1)),
            _ if won => Some((kind, 1)),
            _ => None,
        };
        if self.has(Trait::Superstitious) {
            if won {
                self.lucky_floor.get_or_insert(kind);
            }
        } else if self
            .win_streak
            .is_some_and(|(_, n)| n >= traits.superstitious.earned_wins)
            && self.earn(Trait::Superstitious)
        {
            self.lucky_floor = Some(kind);
        }
        if won && self.record.wins >= traits.pack_leader.earned_wins {
            self.earn(Trait::PackLeader);
        }
    }

    /// Takes `t` unless it has it or a trait that excludes it; whether it did.
    fn earn(&mut self, t: Trait) -> bool {
        let open = !self.traits.iter().any(|&had| had.excludes(t));
        if open {
            self.traits.push(t);
        }
        open
    }

    /// Whether it bears a grudge against the fighter `id`.
    #[must_use]
    pub fn bears_grudge(&self, id: u64) -> bool {
        self.grudges.iter().any(|&(g, _)| g == id)
    }

    /// What a melee on the floor of `kind`, ended with `results`, one per fighter in
    /// order, leaves `fighters` (see [`CareerFighter::remember`]): its winner beat all
    /// the others, who lost to it.
    pub(crate) fn remember_melee(
        fighters: &mut [Self],
        results: &[FightResult],
        kind: ArenaKind,
        rules: &FighterRules,
    ) {
        let names: Vec<(u64, FighterName)> =
            fighters.iter().map(|f| (f.id, f.name.clone())).collect();
        let winner = results.iter().position(|&r| r == FightResult::Won);
        for (i, f) in fighters.iter_mut().enumerate() {
            let result = results.get(i).copied().unwrap_or(FightResult::Unfinished);
            let opponents: Vec<(u64, &FighterName)> = names
                .iter()
                .enumerate()
                .filter(|&(k, _)| {
                    if result == FightResult::Won {
                        k != i
                    } else {
                        Some(k) == winner
                    }
                })
                .map(|(_, (id, name))| (*id, name))
                .collect();
            f.remember_all(&opponents, kind, result, rules);
        }
    }

    /// A week in a club whose `fighters` may have a pack leader: every active fighter
    /// but it is lifted.
    pub fn follow_pack_leaders(fighters: &mut [Self], rules: &FighterRules) {
        let leaders: Vec<usize> = (0..fighters.len())
            .filter(|&i| fighters[i].status == Status::Active)
            .filter(|&i| fighters[i].has(Trait::PackLeader))
            .collect();
        let lift = MoraleEvent::Lifted(rules.traits.pack_leader.weekly_morale);
        for (i, f) in fighters.iter_mut().enumerate() {
            if f.status == Status::Active && leaders.iter().any(|&l| l != i) {
                f.feel(lift, rules);
            }
        }
    }

    /// Its morale after `event`, the change scaled by its temperament's `morale_percent`.
    pub(super) fn feel(&mut self, event: MoraleEvent, rules: &FighterRules) {
        let before = self.morale.value();
        let after = self.morale.after(event, &rules.morale).value();
        let percent = self.temperament(rules).morale_percent;
        let value = if after < before {
            before.saturating_sub(percent_of(before - after, percent))
        } else {
            before.saturating_add(percent_of(after - before, percent))
        };
        self.morale = Morale::new(value);
    }
}
