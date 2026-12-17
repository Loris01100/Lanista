//! The career fighter: everything about a fighter that lasts from week to week.
//! One week of their life (care, rest, training or a fight, healing, ageing) is in
//! `week`, their fights in `fight`, their ties, traits and morale in `mind`.

use rand::{Rng, RngExt};
use serde::{Deserialize, Serialize};

use crate::colosseum::{ColosseumId, Contender, Continent};
use crate::combat::{Arena, ArenaKind};
use crate::design_data::{DesignData, FighterRules};
use crate::duel::STATS;
use crate::economy::Contract;
use crate::fighter::appearance::Appearance;
use crate::fighter::equipment::Refused;
use crate::fighter::fame::{Fame, FightResult};
use crate::fighter::form::Form;
use crate::fighter::illness::Illness;
use crate::fighter::injury::{Injury, Side, injured_stats};
use crate::fighter::melee::melee_start;
use crate::fighter::morale::Morale;
use crate::fighter::personality::{Personality, TemperamentRules};
use crate::fighter::progression::random_potential;
use crate::fighter::traits::Trait;
use crate::fighter::{ClassId, Stats};
use crate::names::FighterName;
use crate::relations::Tie;

pub mod entries;
mod fight;
mod mind;
mod week;

pub use fight::{FightSetup, FightSummary};
pub use week::{
    Activity, Duty, Orders, REST_BELOW_FORM, WeekPlan, WeekReport, badly_hurt_or_ill, ordered_plan,
    suggested_plan,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Active,
    /// Stopped: decided by the fighter only, or forced by too many limbs lost
    /// (`retirement::too_maimed`).
    Retired,
    Dead,
    /// Sold to another club: the fighter goes on there, and this entry is its past here.
    Sold,
    /// Let go by its club: a free agent now.
    Released,
}

/// Fights won, lost (given up included) and drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

impl Record {
    fn add(&mut self, result: FightResult) {
        match result {
            FightResult::Won => self.wins += 1,
            FightResult::Lost | FightResult::GaveUp => self.losses += 1,
            FightResult::Unfinished => self.draws += 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CareerFighter {
    /// Its number in the world, given as it comes into it (`GameState::named`) and to
    /// no one else; 0 for a fighter out of a game.
    #[serde(default)]
    pub id: u64,
    pub class: ClassId,
    /// Its stage name, given as it comes into the world (`GameState::named`); empty
    /// for a fighter out of a game.
    #[serde(default)]
    pub name: FighterName,
    /// The key of its culture in `data/names.ron`, which named it: its continent is
    /// the culture's.
    #[serde(default)]
    pub culture: String,
    /// Trained stats, before injuries, illness and morale.
    pub stats: Stats,
    /// Hidden: the highest each stat can reach by progressing.
    pub potential: Stats,
    pub dominant_hand: Side,
    /// Strikes as well with both hands: no malus with two weapons.
    #[serde(default)]
    pub ambidextrous: bool,
    /// Its loadout, an index of its class's `loadouts`: the last one its club chose
    /// (`WeekPlan::loadout`).
    #[serde(default)]
    pub loadout: usize,
    /// The stat its training aims at, an index of [`Stats::to_array`], or all of them:
    /// the last one its club chose (`WeekPlan::focus`).
    #[serde(default)]
    pub focus: Option<usize>,
    /// What its club has it do week after week (`suggested_plan`).
    #[serde(default)]
    pub orders: Orders,
    /// Its ease with each loadout of its class, from 0 to 100 (`EaseRules`): drawn as a
    /// recruit, raised by each fight in it.
    #[serde(default)]
    pub ease: Vec<u32>,
    /// In years.
    pub age: u32,
    pub personality: Personality,
    /// Its traits, none at first, each earned in its career for life.
    #[serde(default)]
    pub traits: Vec<Trait>,
    /// The fighters that beat a spiteful one in a duel and it has not beaten since, by
    /// `id`, with their name to tell them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grudges: Vec<(u64, FighterName)>,
    /// The floor of a superstitious fighter's first duel won.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky_floor: Option<ArenaKind>,
    /// Who beat it in a duel, by `id`, once a defeat, until it turns spiteful.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub defeats_by: Vec<u64>,
    /// The floor of its last duels, all won, and how many.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_streak: Option<(ArenaKind, u32)>,
    /// Its last weeks, all of rest or all of training, and how many.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routine: Option<(Activity, u32)>,
    /// Its fights on a great stage (`VainRules::great_prestige`, or for a title).
    #[serde(default)]
    pub great_stages: u32,
    pub morale: Morale,
    pub fame: Fame,
    pub form: Form,
    pub injuries: Vec<Injury>,
    pub illness: Option<Illness>,
    pub status: Status,
    #[serde(default)]
    pub record: Record,
    /// The record since the last birthday, the start of the last off-season: worth
    /// stats at the next one.
    #[serde(default)]
    pub season_record: Record,
    /// Weeks the player's club observed it: the more, the more of its stats are seen,
    /// and the narrower (`market::stat_ranges`).
    #[serde(default)]
    pub observed_weeks: u32,
    /// How it looks, for life.
    pub appearance: Appearance,
    /// The week it joined its club by a signing or a sale; `None` for one there from
    /// the start. It may not be sold before `GameState::sellable_from`.
    pub joined: Option<u64>,
    /// Its contract with the player's club, while there; `None` anywhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<Contract>,
    /// Where it went, for the entry a rival club's fighter or a free agent left behind:
    /// the fighter lives on there, and this entry keeps only its class and status
    /// (`CareerFighter::moved`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_to: Option<Contender>,
    /// What it feels for the clubs it was in (`TieRules`), none at 0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ties: Vec<Tie>,
    /// The continent it is on, where it fights: its club's as it comes into the world,
    /// its culture's for a free agent (`GameState::named`), then wherever it travelled
    /// ([`Activity::Travel`]). `None`, for a fighter out of a game: on every continent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Continent>,
    /// Joined a club of another continent than its own: its next week is the journey
    /// to it (`GameState::ordered_plan`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub homebound: bool,
}

impl CareerFighter {
    /// A new fighter: random class, stats within `rules.career.stats_spread_percent` of the
    /// standard duel's, hidden potential, dominant hand, age, personality, look and ease
    /// with each loadout, in the one it is most at ease with;
    /// no trait, neutral morale, no fame, full form, healthy.
    ///
    /// # Panics
    /// If `data` has no class, which [`DesignData::from_ron`] rejects: a bug, not a data error.
    pub fn random<R: Rng + ?Sized>(rng: &mut R, data: &DesignData) -> Self {
        assert!(!data.classes.is_empty(), "no class in the design data");
        let rules = &data.fighter;
        let class_count = u32::try_from(data.classes.len()).unwrap_or(u32::MAX);
        let class = ClassId(rng.random_range(0..class_count));
        let spread = rules.career.stats_spread_percent.min(100);
        let stats = Stats::from_array(STATS.to_array().map(|value| {
            let percent = 100 - spread + rng.random_range(0..=2 * spread);
            crate::fighter::percent_of(value, percent).max(1)
        }));
        let potential = random_potential(rng, stats, &rules.progression);
        let hand = rng.random_range(0..100);
        let ambidextrous = hand < rules.career.ambidextrous_percent;
        let dominant_hand = if hand < rules.career.right_handed_percent {
            Side::Right
        } else {
            Side::Left
        };
        let (youngest, oldest) = rules.career.start_age;
        let age = rng.random_range(youngest..=oldest);
        let personality = Personality::random(rng, &rules.personality);
        let appearance = Appearance::random(rng, &rules.appearance);
        let loadouts = data.class(class).map_or(0, |c| c.loadouts.len());
        let ease = rules.ease.random(rng, loadouts);
        let mut fighter = Self {
            id: 0,
            class,
            name: FighterName::default(),
            culture: String::new(),
            stats,
            potential,
            dominant_hand,
            ambidextrous,
            loadout: 0,
            focus: None,
            orders: Orders::default(),
            ease,
            age,
            personality,
            traits: Vec::new(),
            grudges: Vec::new(),
            lucky_floor: None,
            defeats_by: Vec::new(),
            win_streak: None,
            routine: None,
            great_stages: 0,
            morale: Morale::neutral(),
            fame: Fame::default(),
            form: Form::full(),
            injuries: Vec::new(),
            illness: None,
            status: Status::Active,
            record: Record::default(),
            season_record: Record::default(),
            observed_weeks: 0,
            appearance,
            joined: None,
            contract: None,
            moved_to: None,
            ties: Vec::new(),
            location: None,
            homebound: false,
        };
        fighter.loadout = fighter.preferred_loadout();
        fighter
    }

    /// The loadout its club picks for it: the one it is most at ease with, the first
    /// of them on a tie.
    #[must_use]
    pub fn preferred_loadout(&self) -> usize {
        let best = self.ease.iter().max().copied().unwrap_or(0);
        self.ease.iter().position(|&e| e == best).unwrap_or(0)
    }

    /// Its ease with `loadout`; full for a loadout it has none for.
    #[must_use]
    pub fn ease_with(&self, loadout: usize) -> u32 {
        self.ease.get(loadout).copied().unwrap_or(100)
    }

    /// The entry it leaves behind on going to `to`: its class, name and culture, and
    /// its status; the rest is blank, the fighter living on at `to`.
    #[must_use]
    pub fn moved(&self, to: Contender) -> Self {
        Self {
            name: self.name.clone(),
            culture: self.culture.clone(),
            ..Self::moved_entry(self.class, self.status, to)
        }
    }

    fn moved_entry(class: ClassId, status: Status, to: Contender) -> Self {
        Self {
            id: 0,
            class,
            name: FighterName::default(),
            culture: String::new(),
            stats: Stats::default(),
            potential: Stats::default(),
            dominant_hand: Side::Right,
            ambidextrous: false,
            loadout: 0,
            focus: None,
            orders: Orders::default(),
            ease: Vec::new(),
            age: 0,
            personality: Personality::neutral(),
            traits: Vec::new(),
            grudges: Vec::new(),
            lucky_floor: None,
            defeats_by: Vec::new(),
            win_streak: None,
            routine: None,
            great_stages: 0,
            morale: Morale::neutral(),
            fame: Fame::default(),
            form: Form::full(),
            injuries: Vec::new(),
            illness: None,
            status,
            record: Record::default(),
            season_record: Record::default(),
            observed_weeks: 0,
            appearance: Appearance::default(),
            joined: None,
            contract: None,
            moved_to: Some(to),
            ties: Vec::new(),
            location: None,
            homebound: false,
        }
    }

    /// Stats in a fight: the trained ones lowered by injuries and illness,
    /// then with morale's bonus or malus.
    #[must_use]
    pub fn fighting_stats(&self, rules: &FighterRules) -> Stats {
        let mut stats = injured_stats(
            self.stats,
            &self.injuries,
            self.dominant_hand,
            &rules.injury,
        );
        if let Some(illness) = &self.illness {
            stats = illness.ill_stats(stats, &rules.illness);
        }
        self.morale.combat_stats(stats, &rules.morale)
    }

    #[must_use]
    pub fn permanent_injuries(&self) -> u32 {
        let count = self.injuries.iter().filter(|i| i.is_permanent()).count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// Whether it is on `continent`, where it may fight; one out of a game is on
    /// every continent.
    #[must_use]
    pub fn is_on(&self, continent: Continent) -> bool {
        self.location.is_none_or(|here| here == continent)
    }

    /// Its journey to `continent` is over: it is there.
    pub fn arrive(&mut self, continent: Continent) {
        self.location = Some(continent);
        self.homebound = false;
    }

    #[must_use]
    pub fn has(&self, t: Trait) -> bool {
        self.traits.contains(&t)
    }

    /// Its temperament's trade-off.
    fn temperament<'a>(&self, rules: &'a FighterRules) -> &'a TemperamentRules {
        rules
            .personality
            .temperaments
            .get(self.personality.temperament)
    }

    /// Whether this fighter's fighting stats add up to more than `other`'s.
    #[must_use]
    pub fn stronger_than(&self, other: &Self, rules: &FighterRules) -> bool {
        self.strength(rules) > other.strength(rules)
    }

    /// Its fighting stats added up.
    pub(crate) fn strength(&self, rules: &FighterRules) -> u64 {
        let stats = self.fighting_stats(rules).to_array();
        stats.iter().map(|&v| u64::from(v)).sum()
    }
}

impl Activity {
    /// Whether the fighter fights this week: a duel or a melee.
    #[must_use]
    pub fn fights(self) -> bool {
        !matches!(self, Self::Rest | Self::Train | Self::Travel(_))
    }

    /// The colosseum the fighter fights in this week.
    #[must_use]
    pub fn colosseum(self) -> Option<ColosseumId> {
        match self {
            Self::Rest | Self::Train | Self::Travel(_) => None,
            Self::Fight(c) | Self::TitleFight(c) | Self::Challenge(c, _) | Self::Melee(c) => {
                Some(c)
            }
        }
    }
}

impl Duty {
    /// The standing activity that repeats `activity`, if one does: a title fight, a
    /// challenge or a melee is for one week only.
    #[must_use]
    pub fn repeating(activity: Activity) -> Option<Self> {
        match activity {
            Activity::Rest => Some(Self::Rest),
            Activity::Train => Some(Self::Train),
            Activity::Fight(id) => Some(Self::Fight(id)),
            Activity::TitleFight(_)
            | Activity::Challenge(..)
            | Activity::Melee(_)
            | Activity::Travel(_) => None,
        }
    }
}

impl WeekReport {
    fn new(plan: WeekPlan, care_cost: u32) -> Self {
        Self {
            plan,
            care_cost,
            fight: None,
            new_injury: None,
            after_effect_spared: false,
            healed_injuries: Vec::new(),
            new_illness: None,
            illness_healed: false,
            birthday: false,
            season_gains: 0,
        }
    }
}

impl FightSummary {
    /// The fight before its first tick: playing it with utility AIs gives this very
    /// fight, to watch it.
    #[must_use]
    pub fn start(&self, data: &DesignData) -> Arena {
        self.setup.arena(self.seed, data)
    }

    /// The others before the fight, in the arena's order: one in a duel.
    pub fn opponents(&self) -> impl Iterator<Item = &CareerFighter> {
        let me = usize::try_from(self.me.0).unwrap_or(usize::MAX);
        let fighters = self.setup.fighters.iter().enumerate();
        fighters.filter(move |&(i, _)| i != me).map(|(_, f)| f)
    }

    /// The opponent of a duel, the first other fighter of a melee.
    #[must_use]
    pub fn opponent(&self) -> Option<&CareerFighter> {
        self.opponents().next()
    }

    /// Whether more than two fought.
    #[must_use]
    pub fn is_melee(&self) -> bool {
        self.setup.fighters.len() > 2
    }

    /// The career fighter's line of the report.
    #[must_use]
    pub fn mine(&self) -> Option<&crate::log::FighterReport> {
        self.report.fighters.get(usize::try_from(self.me.0).ok()?)
    }
}

impl FightSetup {
    /// The arena of the fight before its first tick, seeded with `seed`.
    #[must_use]
    pub fn arena(&self, seed: u64, data: &DesignData) -> Arena {
        match self.fighters.as_slice() {
            [me, opponent] if !self.melee => {
                let refused = self.entrants.first().map_or(Refused::NONE, |e| e.refused);
                me.duel_arena(opponent, (self.floor, refused), seed, data)
            }
            fighters => melee_start(fighters, &self.entrants, self.floor, seed, data),
        }
    }
}

/// Starting values of generated fighters, from `data/fighter.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CareerRules {
    /// Youngest and oldest age of a generated fighter.
    pub start_age: (u32, u32),
    /// A generated fighter's stats sit within this percentage of the standard duel's.
    pub stats_spread_percent: u32,
    /// Chance, in percent, that a generated fighter is right-handed.
    pub right_handed_percent: u32,
    /// Chance, in percent, that a generated fighter is ambidextrous: the lowest rolls
    /// of the right-handed ones.
    pub ambidextrous_percent: u32,
    /// Fights from which a fighter is a veteran, played by its class's most advanced
    /// learned model rather than the recruits' one.
    pub veteran_fights: u32,
}

#[cfg(test)]
mod tests;
