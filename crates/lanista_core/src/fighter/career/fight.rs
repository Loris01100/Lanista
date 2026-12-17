//! A fighter's fights: the combatant it becomes, the duel's arena, and what a fight
//! brings it (fame, wounds, death), fought for real or through the statistical model.

use rand::{Rng, RngExt};
use serde::{Deserialize, Serialize};

use super::{CareerFighter, Status};
use crate::combat::{Arena, ArenaKind, Floor, Vec2};
use crate::design_data::{DesignData, FighterRules};
use crate::duel::play;
use crate::fighter::equipment::{OffHand, Refused};
use crate::fighter::fame::{FightOutcome, FightResult};
use crate::fighter::form::FormEvent;
use crate::fighter::injury::{
    Injury, Location, bleeding_wound, fatal_blow_wound, has_lost, roll_injury, severed_limb_wound,
    spare_after_effect, stun_wound,
};
use crate::fighter::melee::Entrant;
use crate::fighter::morale::MoraleEvent;
use crate::fighter::personality::Temperament;
use crate::fighter::progression::ProgressEvent;
use crate::fighter::retirement::too_maimed;
use crate::fighter::traits::Trait;
use crate::fighter::{Condition, Fighter, FighterId, percent_of};
use crate::log::{Report, places};
use crate::staff::Medicine;
use crate::stat_model::Ending;

impl CareerFighter {
    /// This fighter ready to fight in an arena, as fighter `id` at `position`, in its
    /// loadout, with what its off hand brings and the speed it keeps, and without the `refused` pieces of
    /// equipment: their maluses on its stats, its cutting hits blunt without weapon.
    ///
    /// # Panics
    /// If its class is not in `data`.
    #[must_use]
    pub fn combat_fighter(
        &self,
        id: FighterId,
        refused: Refused,
        data: &DesignData,
        position: Vec2,
    ) -> Fighter {
        self.combat_fighter_at(id, (refused, 100), data, position)
    }

    /// Hit points at or below which it gives up, out of `max_hp`: at the percentage its
    /// orders give, else at its own threshold, from its boldness
    /// (`Personality::surrender_hp`).
    #[must_use]
    pub fn surrender_hp(&self, max_hp: u32, rules: &FighterRules) -> u32 {
        match self.orders.surrender {
            Some(percent) => percent_of(max_hp, percent.min(100)),
            None => self.personality.surrender_hp(max_hp, &rules.personality),
        }
    }

    /// As [`CareerFighter::combat_fighter`], with `percent` of every stat.
    pub(crate) fn combat_fighter_at(
        &self,
        id: FighterId,
        (refused, percent): (Refused, u32),
        data: &DesignData,
        position: Vec2,
    ) -> Fighter {
        let class_data = data.class(self.class).expect("a class of the design data");
        let rules = &data.fighter;
        let equipment = &rules.equipment;
        let mut stats = self.fighting_stats(rules);
        if let Some(loadout) = class_data.loadout(self.loadout) {
            stats = loadout.stats(stats, self.ambidextrous, equipment);
        }
        let stats = rules.ease.stats(stats, self.ease_with(self.loadout));
        let stats = refused
            .stats(stats, equipment)
            .map(|v| percent_of(v, percent));
        let class = (class_data, self.loadout);
        let mut fighter = Fighter::in_loadout(id, self.class, class, stats, position);
        if fighter.off_hand == OffHand::Shield {
            fighter.shield_percent = equipment.shield_defense_percent;
        }
        fighter.surrender_hp = self.surrender_hp(stats.hp, rules);
        fighter.appearance = self.appearance.clone();
        fighter.refused = refused;
        fighter.ease = self.ease_with(self.loadout);
        let models = usize::try_from(self.class.0)
            .ok()
            .and_then(|c| data.models.get(c));
        let record = self.record;
        fighter.model = models.and_then(|m| {
            if record.wins + record.losses + record.draws >= rules.career.veteran_fights {
                m.veteran.clone()
            } else {
                m.recruit.clone()
            }
        });
        fighter.condition = Condition {
            personality: self.personality,
            morale: self.morale,
            form: self.form,
            injuries: self.injuries.clone(),
            illness: self.illness,
        };
        fighter
    }

    /// A duel between this fighter, `FighterId(0)`, without the `refused` pieces of
    /// equipment, and `opponent`, `FighterId(1)`, fully equipped, on the floor of `kind`,
    /// played to its end: its seed, and the arena before its first tick and after its
    /// last. They start at 15 % and 85 % of the width, mid-height.
    pub fn duel<R: Rng + ?Sized>(
        &self,
        opponent: &Self,
        (floor, refused): (Floor, Refused),
        rng: &mut R,
        data: &DesignData,
    ) -> (u64, Arena, Arena) {
        let seed = rng.random::<u64>();
        let start = self.duel_arena(opponent, (floor, refused), seed, data);
        let mut arena = start.clone();
        play(&mut arena);
        (seed, start, arena)
    }

    /// The arena of this fighter's duel against `opponent` on `floor`, before the first
    /// tick: this fighter is `FighterId(0)`, without the `refused` pieces of equipment.
    #[must_use]
    pub fn duel_arena(
        &self,
        opponent: &Self,
        (floor, refused): (Floor, Refused),
        seed: u64,
        data: &DesignData,
    ) -> Arena {
        let kind = floor.kind;
        let layout = data.combat.arenas.get(kind);
        let (width, middle) = (layout.width, layout.height / 2.0);
        let (left, right) = (
            Vec2::new(width * 0.15, middle),
            Vec2::new(width * 0.85, middle),
        );
        let fighters = vec![
            self.duel_fighter(opponent, (FighterId(0), refused, kind), data, left),
            opponent.duel_fighter(self, (FighterId(1), Refused::NONE, kind), data, right),
        ];
        Arena::new(width, layout.height, fighters, seed)
            .with_rules(&data.combat)
            .with_layout(layout, floor.element)
    }

    /// This fighter ready for a duel against `opponent` on the floor of `kind`, as fighter
    /// `id` without the `refused` pieces of equipment, at `position`: as
    /// [`CareerFighter::combat_fighter`], but a proud one keeps only
    /// `proud_surrender_percent` of its surrender threshold against a weaker opponent, a
    /// spiteful one is stronger against a fighter it bears a grudge against, and a
    /// superstitious one on its lucky floor.
    pub(super) fn duel_fighter(
        &self,
        opponent: &Self,
        (id, refused, kind): (FighterId, Refused, ArenaKind),
        data: &DesignData,
        position: Vec2,
    ) -> Fighter {
        let grudge = self.bears_grudge(opponent.id);
        let percent = self.trait_percent(kind, grudge, &data.fighter);
        let mut fighter = self.combat_fighter_at(id, (refused, percent), data, position);
        if self.personality.temperament == Temperament::Proud
            && self.orders.surrender.is_none()
            && self.stronger_than(opponent, &data.fighter)
        {
            let percent = data.fighter.personality.proud_surrender_percent;
            fighter.surrender_hp = percent_of(fighter.surrender_hp, percent);
        }
        fighter
    }

    /// Its percent of every stat in a fight on the floor of `kind`, facing a fighter it
    /// bears a grudge against or not (`grudge`): more for a spiteful one facing one, and
    /// for a superstitious one on its lucky floor.
    pub(crate) fn trait_percent(&self, kind: ArenaKind, grudge: bool, rules: &FighterRules) -> u32 {
        let traits = &rules.traits;
        let mut percent = 100;
        if self.has(Trait::Spiteful) && grudge {
            percent = percent_of(percent, traits.spiteful.grudge_percent);
        }
        if self.has(Trait::Superstitious) && self.lucky_floor == Some(kind) {
            percent = percent_of(percent, traits.superstitious.lucky_percent);
        }
        percent
    }

    /// The fame, record and death the finished fight in `arena`, where this fighter was
    /// `id` without the `refused` pieces of equipment, brings (see `take_side`).
    fn take_fame_and_death<R: Rng + ?Sized>(
        &mut self,
        arena: &Arena,
        (id, refused): (FighterId, Refused),
        against_stronger: bool,
        rng: &mut R,
        rules: &FighterRules,
    ) -> Taken {
        let side = Ending::from_arena(arena, id, &rules.fame);
        let bonus = refused.fame_bonus(&rules.fame);
        self.take_side(side, against_stronger, bonus, rng, rules)
    }

    /// The fame, record and death `side` brings: a beheaded fighter dies; one brought
    /// to 0 HP otherwise survives with a chance of `InjuryRules::fatal_blow_survival`,
    /// and a severe wound; one that lost a limb keeps it lost (a permanent injury); a
    /// stunned one keeps a severe head wound with `InjuryRules::stun_wound_chance`; one
    /// that bled, a light or medium wound where it first bled (`bleeding_wound`).
    /// `bonus` fame comes whatever the result: refused equipment, a place in a melee.
    /// The wound is returned with the outcome and the fame change, not yet taken.
    pub(crate) fn take_side<R: Rng + ?Sized>(
        &mut self,
        side: Ending,
        against_stronger: bool,
        bonus: u32,
        rng: &mut R,
        rules: &FighterRules,
    ) -> Taken {
        let outcome = FightOutcome {
            result: side.result,
            against_stronger,
            spectacular_hits: side.spectacular_hits,
        };
        let bonus = i32::try_from(bonus).unwrap_or(i32::MAX);
        let fame_change = outcome.fame_change(&rules.fame).saturating_add(bonus);
        self.take_fame_and_side(side, (against_stronger, fame_change), rng, rules)
    }

    /// As [`CareerFighter::take_side`], but `fame_change` is all the fame the fight
    /// brings, whatever its result: a melee's. Its temperament's `fame_percent` scales it.
    pub(crate) fn take_fame_and_side<R: Rng + ?Sized>(
        &mut self,
        side: Ending,
        (against_stronger, fame_change): (bool, i32),
        rng: &mut R,
        rules: &FighterRules,
    ) -> Taken {
        let outcome = FightOutcome {
            result: side.result,
            against_stronger,
            spectacular_hits: side.spectacular_hits,
        };
        let percent = i64::from(self.temperament(rules).fame_percent);
        let fame_change = i32::try_from(i64::from(fame_change) * percent / 100).unwrap_or(i32::MAX);
        self.fame = self.fame.changed_by(fame_change);
        self.record.add(outcome.result);
        self.season_record.add(outcome.result);
        let mut wound = None;
        if side.severed == Some(Location::Head) {
            self.status = Status::Dead;
        } else if side.died {
            if rng.random_bool(rules.injury.fatal_blow_survival) {
                wound = Some(fatal_blow_wound(rng, &rules.injury));
            } else {
                self.status = Status::Dead;
            }
        } else if let Some(limb) = side.severed {
            // A stump: nothing more to lose.
            wound = (!has_lost(&self.injuries, limb)).then(|| severed_limb_wound(limb));
        } else if side.stunned && rng.random_bool(rules.injury.stun_wound_chance) {
            wound = Some(stun_wound(rng, &rules.injury));
        } else if let Some(part) = side.bled {
            wound = Some(bleeding_wound(rng, part, &rules.injury));
        }
        Taken {
            outcome,
            fame_change,
            wound,
        }
    }

    fn take_injury(&mut self, injury: Injury, rules: &FighterRules) {
        self.injuries.push(injury);
        self.feel(MoraleEvent::Injury, rules);
    }

    /// A fight against `opponent` that the statistical model resolves instead of a
    /// duel, taking only fame, record and death to both: all a title defense between
    /// rival fighters leaves, in an arena of `kind`. Returns the outcome and fame change
    /// of each, this fighter's first.
    pub fn modelled_fame_and_death<R: Rng + ?Sized>(
        &mut self,
        opponent: &mut Self,
        kind: ArenaKind,
        rng: &mut R,
        data: &DesignData,
    ) -> [(FightOutcome, i32); 2] {
        let rules = &data.fighter;
        let [mine, theirs] = self.modelled_sides(opponent, kind, rng, data);
        for (fighter, taken) in [(&mut *self, mine), (&mut *opponent, theirs)] {
            if let Some(wound) = taken.wound {
                fighter.take_injury(wound, rules);
            }
        }
        [
            (mine.outcome, mine.fame_change),
            (theirs.outcome, theirs.fame_change),
        ]
    }

    /// The fight against `opponent` in an arena of `kind` as the statistical model
    /// resolves it, taken by both (see `take_side`), this fighter's first.
    fn modelled_sides<R: Rng + ?Sized>(
        &mut self,
        opponent: &mut Self,
        kind: ArenaKind,
        rng: &mut R,
        data: &DesignData,
    ) -> [Taken; 2] {
        let rules = &data.fighter;
        let origin = Vec2::new(0.0, 0.0);
        let [mine, theirs] = data.stat_model.get(kind).resolve(
            &self.duel_fighter(opponent, (FighterId(0), Refused::NONE, kind), data, origin),
            &opponent.duel_fighter(self, (FighterId(1), Refused::NONE, kind), data, origin),
            &data.combat.hits,
            rng,
        );
        let stronger = opponent.stronger_than(self, rules);
        let weaker = self.stronger_than(opponent, rules);
        let taken = [
            self.take_side(mine, stronger, 0, rng, rules),
            opponent.take_side(theirs, weaker, 0, rng, rules),
        ];
        self.remember(opponent, kind, taken[0].outcome.result, rules);
        opponent.remember(self, kind, taken[1].outcome.result, rules);
        taken
    }

    /// A fight between rival fighters against `opponent` in an arena of `kind`, resolved
    /// by the statistical model: fame, record and death, then what the fight leaves both
    /// (`after_fight`, with `form`'s cost and each one's doctor's `medicine`, this
    /// fighter's first). Neither ends its week. Returns this fighter's result.
    pub fn modelled_fight<R: Rng + ?Sized>(
        &mut self,
        opponent: &mut Self,
        kind: ArenaKind,
        form: FormEvent,
        medicine: [Medicine; 2],
        rng: &mut R,
        data: &DesignData,
    ) -> FightResult {
        let [mine, theirs] = self.modelled_sides(opponent, kind, rng, data);
        let rules = &data.fighter;
        self.after_fight(mine, form, medicine[0], rng, rules);
        opponent.after_fight(theirs, form, medicine[1], rng, rules);
        mine.outcome.result
    }

    /// The same as [`CareerFighter::modelled_fight`], but played as a real duel: what
    /// the `compare` tool sets the model against. Returns this fighter's result.
    pub fn dueled_fight<R: Rng + ?Sized>(
        &mut self,
        opponent: &mut Self,
        floor: Floor,
        form: FormEvent,
        rng: &mut R,
        data: &DesignData,
    ) -> FightResult {
        let alone = [Medicine::default(); 2];
        let equipped = (floor, Refused::NONE);
        let (summary, _, _) = self.fight(opponent, equipped, form, alone, rng, data);
        summary.result
    }

    /// A duel against `opponent` on `floor`, without the `refused` pieces of
    /// equipment, then its effects on both: fame, death, morale, form (`form`'s cost),
    /// illness worsening, a possible injury and progression. Returns this fighter's new
    /// injury, and whether its doctor's `medicine` (the first, the opponent's doctor's
    /// second) spared it an after-effect.
    pub(super) fn fight<R: Rng + ?Sized>(
        &mut self,
        opponent: &mut Self,
        (floor, refused): (Floor, Refused),
        form: FormEvent,
        medicine: [Medicine; 2],
        rng: &mut R,
        data: &DesignData,
    ) -> (FightSummary, Option<Injury>, bool) {
        let rules = &data.fighter;
        let kind = floor.kind;
        let (seed, _, arena) = self.duel(opponent, (floor, refused), rng, data);
        let stronger = opponent.stronger_than(self, rules);
        let weaker = self.stronger_than(opponent, rules);
        let setup = FightSetup {
            floor,
            fighters: vec![self.clone(), opponent.clone()],
            entrants: vec![
                Entrant {
                    refused,
                    ..Entrant::default()
                },
                Entrant::default(),
            ],
            melee: false,
        };
        let equipped = (FighterId(1), Refused::NONE);
        let theirs = opponent.take_fame_and_death(&arena, equipped, weaker, rng, rules);
        let mine = self.take_fame_and_death(&arena, (FighterId(0), refused), stronger, rng, rules);
        self.remember(opponent, kind, mine.outcome.result, rules);
        opponent.remember(self, kind, theirs.outcome.result, rules);
        let died = self.status == Status::Dead;
        // Fallen at 0 HP in the arena, yet alive after the fight.
        let survived = |id: usize, fighter: &Self| {
            arena.fighters.get(id).is_some_and(|f| !f.is_alive()) && fighter.status != Status::Dead
        };
        let summary = FightSummary {
            seed,
            setup,
            report: Report::new(&arena),
            me: FighterId(0),
            place: places(&arena).first().copied().unwrap_or(1),
            against_stronger: stronger,
            refused,
            result: mine.outcome.result,
            died,
            survived_fatal_blow: vec![survived(0, self), survived(1, opponent)],
            fame_change: mine.fame_change,
            ticks: arena.tick,
        };
        let (injury, spared) = self.after_fight(mine, form, medicine[0], rng, rules);
        opponent.after_fight(theirs, form, medicine[1], rng, rules);
        (summary, injury, spared)
    }

    /// What a fight `taken` leaves a survivor: morale, an injury (returned, with whether
    /// `medicine` kept it from leaving an after-effect): the wound of a fatal blow
    /// survived or of a stun, else a possible one, retiring at once if it leaves too many
    /// limbs lost (`too_maimed`); form (`form`'s cost), illness worsening, progression,
    /// and ease with the loadout fought in.
    pub(crate) fn after_fight<R: Rng + ?Sized>(
        &mut self,
        taken: Taken,
        form: FormEvent,
        medicine: Medicine,
        rng: &mut R,
        rules: &FighterRules,
    ) -> (Option<Injury>, bool) {
        if self.status == Status::Dead {
            return (None, false);
        }
        match taken.outcome.result {
            FightResult::Won => {
                self.feel(MoraleEvent::Victory, rules);
            }
            FightResult::Lost | FightResult::GaveUp => {
                self.feel(MoraleEvent::Defeat, rules);
            }
            FightResult::Unfinished => {}
        }
        if let Ok(gained @ 1..) = u32::try_from(taken.fame_change) {
            self.feel(MoraleEvent::FameGained(gained), rules);
        }
        let (injury, spared) = if taken.wound.is_some() {
            (taken.wound, false)
        } else {
            // The risk follows the form the fighter went in with.
            let percent = self.temperament(rules).injury_percent;
            let rolled = roll_injury(rng, (self.form, percent), &rules.injury, &rules.form);
            let spared_percent = medicine.after_effect_spared_percent;
            let injury = rolled.map(|i| spare_after_effect(rng, i, spared_percent, &rules.injury));
            (
                injury,
                rolled.is_some_and(|i| i.is_permanent()) && injury != rolled,
            )
        };
        if let Some(injury) = injury {
            self.take_injury(injury, rules);
            if too_maimed(&self.injuries, &rules.retirement) {
                self.status = Status::Retired;
            }
        }
        self.form = self.form.after(form, &rules.form);
        self.illness = self
            .illness
            .map(|illness| illness.after_fight(rng, &rules.illness));
        self.progress(ProgressEvent::Fight, rng, rules);
        if let Some(ease) = self.ease.get_mut(self.loadout) {
            *ease = (*ease + rules.ease.per_fight).min(100);
        }
        (injury, spared)
    }
}

/// A fight as one of its fighters, the career fighter, lived it: a duel, or a melee
/// that several of the club's fighters may share, each with its own summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FightSummary {
    /// Replaying the fight with this seed gives the same fight.
    pub seed: u64,
    /// What the fight was played from: with the seed, its arena before the first tick
    /// (`FightSummary::start`).
    pub setup: FightSetup,
    /// Damage dealt and taken and spells cast by each fighter, in the arena's order.
    pub report: Report,
    /// The career fighter in the arena: `FighterId(0)` in a duel.
    pub me: FighterId,
    /// The career fighter's place, 1 the best (see `log::places`).
    pub place: u32,
    /// Stronger than this fighter, or than its average in a melee.
    pub against_stronger: bool,
    /// The pieces of equipment the career fighter fought without.
    pub refused: Refused,
    pub result: FightResult,
    pub died: bool,
    /// Whether each fighter, in the arena's order, fell at 0 HP in the arena and
    /// survived it (`InjuryRules::fatal_blow_survival`): the arena shows it dead, the
    /// fight leaves it alive and badly wounded.
    pub survived_fatal_blow: Vec<bool>,
    pub fame_change: i32,
    pub ticks: u32,
}

/// What a fight is played from, so that its seed plays it again without keeping the
/// fight itself: its floor, and its fighters before it, in the arena's order, each
/// as it went in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FightSetup {
    pub floor: Floor,
    pub fighters: Vec<CareerFighter>,
    /// How each fighter went in, in the same order; only the refused equipment counts
    /// in a duel.
    pub entrants: Vec<Entrant>,
    /// A melee (`melee::melee_start`); else a duel between the first two fighters
    /// (`CareerFighter::duel_arena`).
    pub melee: bool,
}

/// What a fight brings a fighter before its after-effects (see `CareerFighter::take_side`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Taken {
    pub(crate) outcome: FightOutcome,
    pub(crate) fame_change: i32,
    /// The severe wound of a fatal blow survived.
    pub(super) wound: Option<Injury>,
}
