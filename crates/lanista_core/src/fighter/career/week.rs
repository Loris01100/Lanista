//! A fighter's week: its plan, care, rest or training, healing, ageing and report.

use rand::Rng;
use serde::{Deserialize, Serialize};

use super::{CareerFighter, FightSummary, Record, Status};
use crate::colosseum::{ColosseumId, Continent};
use crate::design_data::{DesignData, FighterRules};
use crate::fighter::care::CareRules;
use crate::fighter::equipment::Refused;
use crate::fighter::form::{Form, FormEvent};
use crate::fighter::illness::{Illness, IllnessLevel, roll_illness};
use crate::fighter::injury::{Injury, Severity, heal_week};
use crate::fighter::morale::MoraleEvent;
use crate::fighter::percent_of;
use crate::fighter::progression::{
    ProgressEvent, age_decline, progress, season_gains, season_progress,
};
use crate::fighter::retirement::decides_to_retire;
use crate::fighter::traits::Trait;
use crate::rivals::RivalId;
use crate::staff::{Coaching, Medicine, StaffEffects};

impl CareerFighter {
    /// Its form after a week of rest, an illness slowing it down.
    fn rested_form(&self, rules: &FighterRules) -> Form {
        match &self.illness {
            Some(illness) => illness.rest(self.form, &rules.illness, &rules.form),
            None => self.form.after(FormEvent::Rest, &rules.form),
        }
    }

    /// The form a week of training costs it, less with the trainer's `coaching`, more
    /// when nonchalant.
    fn training_form_lost(&self, coaching: Coaching, rules: &FighterRules) -> u32 {
        let lost = rules.form.training.saturating_sub(coaching.form_spared);
        if self.has(Trait::Nonchalant) {
            percent_of(lost, rules.traits.nonchalant.training_form_percent)
        } else {
            lost
        }
    }

    /// Its form at the end of a week of `activity`, as [`CareerFighter::play_week`] and
    /// the melee change it, the trainer's `coaching` sparing a training: what its sheet
    /// foretells before the week is played.
    #[must_use]
    pub fn form_after_week(
        &self,
        activity: Activity,
        coaching: Coaching,
        rules: &FighterRules,
    ) -> Form {
        let event = match activity {
            Activity::Rest => return self.rested_form(rules),
            Activity::Travel(_) => FormEvent::Travel,
            Activity::Train => {
                let lost = self.training_form_lost(coaching, rules);
                return Form::new(self.form.value().saturating_sub(lost));
            }
            Activity::Fight(_) | Activity::Challenge(..) => FormEvent::Fight,
            Activity::TitleFight(_) => FormEvent::TitleDefense,
            Activity::Melee(_) => FormEvent::Melee,
        };
        self.form.after(event, &rules.form)
    }

    /// The chance a fight injures it once over, at its form now, beyond the wounds the
    /// fight itself deals ([`roll_injury`]).
    #[must_use]
    pub fn injury_risk(&self, rules: &FighterRules) -> f64 {
        let percent = self.temperament(rules).injury_percent;
        let base = rules.injury.chance_per_fight * f64::from(percent) / 100.0;
        self.form.risk(base, &rules.form)
    }

    /// Plays one week following `plan`; `None`, and nothing changes, if the fighter
    /// is retired or dead. In order: care, the week's activity, then healing and
    /// the illness draw; ageing is the off-season's ([`CareerFighter::birthday`]).
    /// A fight is against `opponent`, or a new random fighter without one, in the
    /// colosseum's arena (see [`WorldRules::arena`](crate::colosseum::WorldRules::arena)). The club's
    /// `staff` helps: training gains more and costs less form with the trainer's
    /// coaching, care and injuries follow the doctor's medicine. A melee, which the
    /// world plays with everyone in it ([`CareerFighter::begin_melee_week`]), is a rest
    /// here.
    pub fn play_week<R: Rng + ?Sized>(
        &mut self,
        plan: WeekPlan,
        opponent: Option<(&mut Self, Medicine)>,
        staff: StaffEffects,
        rng: &mut R,
        data: &DesignData,
    ) -> Option<WeekReport> {
        let mut report = self.begin_melee_week(plan, staff, data)?;
        let rules = &data.fighter;
        match plan.activity {
            Activity::Travel(_) => {
                self.form = self.form.after(FormEvent::Travel, &rules.form);
            }
            Activity::Rest | Activity::Melee(_) => {
                let before = self.form.value();
                self.form = self.rested_form(rules);
                if plan.activity == Activity::Rest {
                    let gained = self.form.value().saturating_sub(before);
                    let more = percent_of(gained, staff.ludus.rest);
                    self.form = Form::new(self.form.value().saturating_add(more));
                }
                if !matches!(plan.activity, Activity::Melee(_)) {
                    self.take_rest(rules);
                }
            }
            Activity::Train => {
                let coaching = staff.coaching;
                let lost = self.training_form_lost(coaching, rules);
                let mut coaching_percent = coaching.progress_percent;
                if self.age <= data.ludus.youth_age {
                    coaching_percent += staff.ludus.youth;
                }
                let traits = &rules.traits;
                if self.has(Trait::Workaholic) {
                    coaching_percent += traits.workaholic.training_percent;
                }
                if self.has(Trait::Nonchalant) {
                    self.feel(
                        MoraleEvent::Lowered(traits.nonchalant.training_morale),
                        rules,
                    );
                }
                self.form = Form::new(self.form.value().saturating_sub(lost));
                let focus = self.focus;
                let event = ProgressEvent::Training {
                    coaching_percent,
                    focus,
                };
                self.progress(event, rng, rules);
            }
            Activity::Fight(id) | Activity::TitleFight(id) | Activity::Challenge(id, _) => {
                let form = if matches!(plan.activity, Activity::TitleFight(_)) {
                    FormEvent::TitleDefense
                } else {
                    FormEvent::Fight
                };
                let mut stranger;
                let (opponent, theirs) = if let Some(opponent) = opponent {
                    opponent
                } else {
                    stranger = Self::random(rng, data);
                    (&mut stranger, Medicine::default())
                };
                if matches!(plan.activity, Activity::TitleFight(_)) {
                    self.feel(MoraleEvent::Lifted(staff.ludus.big_fights), rules);
                }
                let medicine = [staff.medicine, theirs];
                let floor = data.world.floor(id);
                let refused = plan.refused;
                let (fight, injury, spared) =
                    self.fight(opponent, (floor, refused), form, medicine, rng, data);
                let prestige = data.world.colosseum(id).map_or(0, |c| c.prestige);
                let title = matches!(plan.activity, Activity::TitleFight(_));
                self.on_stage(prestige, title, rules);
                opponent.on_stage(prestige, title, rules);
                report.fight = Some(fight);
                report.new_injury = injury;
                report.after_effect_spared = spared;
                if self.status == Status::Dead {
                    return Some(report);
                }
            }
        }
        self.end_week(&mut report, rng, data);
        Some(report)
    }

    /// The start of a week whose melee the world plays with everyone in it
    /// (`fighter::melee::play_melee`), and of every week: `plan`'s loadout, then care
    /// following `plan`, at the prices of `staff`'s doctor. `None`, and nothing changes,
    /// if the fighter is retired or dead.
    pub fn begin_melee_week(
        &mut self,
        plan: WeekPlan,
        staff: StaffEffects,
        data: &DesignData,
    ) -> Option<WeekReport> {
        if self.status != Status::Active {
            return None;
        }
        self.keep_routine(plan.activity, &data.fighter.traits);
        self.feel(MoraleEvent::Lifted(staff.ludus.morale), &data.fighter);
        if plan.loadout != self.loadout && self.has(Trait::Superstitious) {
            let lost = data.fighter.traits.superstitious.loadout_morale;
            self.feel(MoraleEvent::Lowered(lost), &data.fighter);
        }
        self.loadout = plan.loadout;
        self.focus = plan.focus;
        let care = staff.medicine.care_rules(&data.fighter.care);
        let care_cost = if plan.care { self.care(&care) } else { 0 };
        Some(WeekReport::new(plan, care_cost))
    }

    /// The end of a week of melee begun with [`CareerFighter::begin_melee_week`]: the
    /// melee as this fighter lived it (`fight`, with its new injury and whether its
    /// doctor spared it an after-effect) told in `report`, then, unless it died,
    /// healing and the illness draw.
    pub fn end_melee_week<R: Rng + ?Sized>(
        &mut self,
        report: &mut WeekReport,
        (fight, injury, spared): (FightSummary, Option<Injury>, bool),
        rng: &mut R,
        data: &DesignData,
    ) {
        report.fight = Some(fight);
        report.new_injury = injury;
        report.after_effect_spared = spared;
        if self.status != Status::Dead {
            self.end_week(report, rng, data);
        }
    }

    /// Price of caring for every injury and illness where `care` helps, without caring.
    #[must_use]
    pub fn care_cost(&self, care: &CareRules) -> u32 {
        let injuries = self.injuries.iter().filter_map(|i| i.care_cost(care));
        let illness = self.illness.and_then(|i| i.care_cost(care));
        injuries.chain(illness).sum()
    }

    /// Cares for every injury and illness where `care` helps; returns the total price.
    fn care(&mut self, care: &CareRules) -> u32 {
        let mut cost = 0_u32;
        for injury in &mut self.injuries {
            cost = cost.saturating_add(injury.treat(care).unwrap_or(0));
        }
        if let Some(illness) = &mut self.illness {
            cost = cost.saturating_add(illness.treat(care).unwrap_or(0));
        }
        cost
    }

    pub(super) fn progress<R: Rng + ?Sized>(
        &mut self,
        event: ProgressEvent,
        rng: &mut R,
        rules: &FighterRules,
    ) {
        self.stats = progress(
            rng,
            self.stats,
            self.potential,
            event,
            self.age,
            self.morale,
            &rules.progression,
        );
    }

    /// What a week of rest does to its morale: the workaholic sulks, the nonchalant
    /// enjoys it.
    fn take_rest(&mut self, rules: &FighterRules) {
        if self.has(Trait::Workaholic) {
            self.feel(
                MoraleEvent::Lowered(rules.traits.workaholic.rest_morale),
                rules,
            );
        }
        if self.has(Trait::Nonchalant) {
            self.feel(
                MoraleEvent::Lifted(rules.traits.nonchalant.rest_morale),
                rules,
            );
        }
    }

    /// The end of a week whose fight was played as someone's opponent: healing and the
    /// illness draw.
    pub fn end_fought_week<R: Rng + ?Sized>(&mut self, rng: &mut R, data: &DesignData) {
        if self.status == Status::Active {
            let plan = WeekPlan {
                activity: Activity::Rest,
                care: false,
                refused: Refused::NONE,
                loadout: self.loadout,
                focus: self.focus,
            };
            self.end_week(&mut WeekReport::new(plan, 0), rng, data);
        }
    }

    /// Healing and the illness draw for a healthy fighter.
    fn end_week<R: Rng + ?Sized>(
        &mut self,
        report: &mut WeekReport,
        rng: &mut R,
        data: &DesignData,
    ) {
        let rules = &data.fighter;
        report.healed_injuries = self
            .injuries
            .iter()
            .filter(|i| !i.is_permanent() && i.weeks_left <= 1)
            .copied()
            .collect();
        heal_week(&mut self.injuries);
        if let Some(illness) = self.illness {
            self.illness = illness.heal_week();
            report.illness_healed = self.illness.is_none();
        } else {
            self.illness = roll_illness(rng, self.form, &rules.illness, &rules.form);
            report.new_illness = self.illness;
            if self.illness.is_some() {
                self.feel(MoraleEvent::Illness, rules);
            }
        }
    }

    /// A year older, at the start of the off-season for everyone (`state::next_week`):
    /// the year's record brings stats (returned), then the age's decline and the
    /// decision to retire.
    pub fn birthday<R: Rng + ?Sized>(&mut self, rng: &mut R, data: &DesignData) -> u32 {
        let rules = &data.fighter;
        self.age += 1;
        let progression = &rules.progression;
        let gains = season_gains(self.season_record, &progression.season);
        self.stats = season_progress(rng, self.stats, self.potential, gains, progression);
        self.season_record = Record::default();
        self.stats = age_decline(self.stats, self.age, progression);
        let permanent = self.permanent_injuries();
        if decides_to_retire(
            rng,
            self.age,
            &self.personality,
            permanent,
            &rules.retirement,
        ) {
            self.status = Status::Retired;
        }
        gains
    }
}

/// What a fighter does in a week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Rest,
    Train,
    /// A duel in this colosseum.
    Fight(ColosseumId),
    /// A duel for this colosseum's title, as its champion or as a challenger from
    /// the top of its ranking; costs the form of a title defense.
    TitleFight(ColosseumId),
    /// A duel in this colosseum against this rival fighter, who challenged the fighter
    /// or accepts its challenge.
    Challenge(ColosseumId, RivalId),
    /// The season-opening melee of this colosseum, in the season's first week only.
    Melee(ColosseumId),
    /// The journey to this continent, a week of rest on the way: the fighter is there
    /// from the next week on.
    Travel(Continent),
}

/// Below this form, `suggested_plan` rests.
pub const REST_BELOW_FORM: u32 = 50;

/// What the player has a fighter do week after week, unless it says otherwise for
/// one week: what [`suggested_plan`] follows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Orders {
    pub activity: Duty,
    /// The equipment it leaves when it fights.
    pub refused: Refused,
    /// Lets its titles go rather than defend them before their deadline.
    pub forfeit: bool,
    /// The percentage of its max HP at which it gives up, one of
    /// `PersonalityRules::surrender_orders`; None: at its own threshold
    /// ([`CareerFighter::surrender_hp`]).
    #[serde(default)]
    pub surrender: Option<u32>,
}

/// The activity of a fighter's [`Orders`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Duty {
    /// Fights on odd weeks in the first colosseum of the club's continent, trains on
    /// even ones.
    #[default]
    Auto,
    /// Fights on odd weeks in this colosseum, trains on even ones.
    Alternate(ColosseumId),
    /// Fights every week in this colosseum.
    Fight(ColosseumId),
    Train,
    Rest,
}

/// The fighter's own [`Orders`] as a plan ([`ordered_plan`]).
#[must_use]
pub fn suggested_plan(fighter: &CareerFighter, week: u64) -> WeekPlan {
    ordered_plan(fighter, fighter.orders, week)
}

/// A simple stand-in for the player's decisions, shared by the `career` tool and the
/// game's default choice: care for anything medium or worse, rest when tired, badly
/// hurt or ill, otherwise follow `orders`; [`Duty::Auto`] fights in colosseum 0.
#[must_use]
pub fn ordered_plan(fighter: &CareerFighter, orders: Orders, week: u64) -> WeekPlan {
    let hurt = badly_hurt_or_ill(fighter);
    let odd = week % 2 == 1;
    let activity = if hurt || fighter.form.value() < REST_BELOW_FORM {
        Activity::Rest
    } else {
        match orders.activity {
            Duty::Auto if odd => Activity::Fight(ColosseumId(0)),
            Duty::Alternate(id) if odd => Activity::Fight(id),
            Duty::Fight(id) => Activity::Fight(id),
            Duty::Rest => Activity::Rest,
            Duty::Auto | Duty::Alternate(_) | Duty::Train => Activity::Train,
        }
    };
    WeekPlan {
        activity,
        care: hurt,
        refused: orders.refused,
        loadout: fighter.loadout,
        focus: fighter.focus,
    }
}

/// A medium or severe injury, or an illness worse than mild: time to rest and care.
#[must_use]
pub fn badly_hurt_or_ill(fighter: &CareerFighter) -> bool {
    let badly_hurt = fighter
        .injuries
        .iter()
        .any(|i| matches!(i.severity, Severity::Medium | Severity::Severe));
    badly_hurt
        || fighter
            .illness
            .is_some_and(|i| i.level != IllnessLevel::Mild)
}

/// The player's decisions for one fighter and one week.
// ponytail: care is all or nothing here; choosing injury by injury comes with
// the fighter screen in phase 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekPlan {
    pub activity: Activity,
    /// Care for every injury and illness where it helps, before the activity.
    pub care: bool,
    /// The pieces of the colosseum's equipment the fighter leaves, if it fights.
    pub refused: Refused,
    /// Its loadout from this week on (`CareerFighter::loadout`).
    pub loadout: usize,
    /// The stat its training aims at from this week on (`CareerFighter::focus`).
    pub focus: Option<usize>,
}

/// What happened in a week.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeekReport {
    pub plan: WeekPlan,
    /// Price of the care given; `state::next_week` takes it from the club's money.
    pub care_cost: u32,
    pub fight: Option<FightSummary>,
    pub new_injury: Option<Injury>,
    /// The doctor kept the new injury from leaving an after-effect: it is only severe.
    pub after_effect_spared: bool,
    pub healed_injuries: Vec<Injury>,
    pub new_illness: Option<Illness>,
    pub illness_healed: bool,
    /// A year went by: the season's gains, one year older, decline from 40,
    /// retirement decision.
    pub birthday: bool,
    /// Stat gains the year's record brought at the birthday.
    pub season_gains: u32,
}
