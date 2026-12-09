//! The ludus: a plan of plots, those the club owns each free or holding a building,
//! built or being built; it buys the parcels next to them.
//! Its rules ([`LudusRules`]) are in `data/ludus.ron`; the week plays the player's
//! [`LudusMove`]s, then pays the upkeep of the buildings standing and moves the
//! constructions on ([`Ludus::week`]).

use crate::economy::Wealth;
use crate::fighter::percent_of;
use crate::relations::TieRules;
use crate::staff::Scouting;
use serde::{Deserialize, Serialize};

/// The ludus's rules, from `data/ludus.ron`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LudusRules {
    /// Plots in a row of the plan.
    pub columns: u32,
    pub rows: u32,
    /// The plot a club starts with, row by row from the top left.
    pub start: u32,
    /// The price of each parcel in turn, one more plot each; past the last, none is sold.
    pub parcel_prices: Vec<u32>,
    /// The share of its effect each copy of a building gives, in percent, the first
    /// copy first: as many copies at most as shares.
    pub copy_percents: Vec<u32>,
    /// The oldest age `Effect::Youth` helps.
    pub youth_age: u32,
    pub families: Vec<Family>,
    /// `Site::building` is an index here.
    pub buildings: Vec<BuildingData>,
    /// What the rival clubs build, by wealth (`Ludus::rival_move`).
    pub rival_plans: RivalPlans,
}

/// The ludus a rival club builds toward, by its wealth: building keys in the order it
/// builds them, a key twice for a second copy.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RivalPlans {
    pub poor: Vec<String>,
    pub modest: Vec<String>,
    pub rich: Vec<String>,
}

impl RivalPlans {
    #[must_use]
    pub fn get(&self, wealth: Wealth) -> &[String] {
        match wealth {
            Wealth::Poor => &self.poor,
            Wealth::Modest => &self.modest,
            Wealth::Rich => &self.rich,
        }
    }
}

impl LudusRules {
    /// Plots in the plan, owned or not.
    #[must_use]
    pub fn plot_count(&self) -> usize {
        usize::try_from(self.columns * self.rows).unwrap_or(0)
    }
}

/// A family of buildings; three of them give the club its specialty.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Family {
    /// Names it in the language files (`family-<key>`).
    pub key: String,
    /// Names the club's title in the language files (`specialty-<key>`).
    pub specialty: String,
    /// What the title does.
    pub title: Title,
}

/// What a specialty title does to the world around the club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Title {
    /// Fighters up to `LudusRules::youth_age` sign for this percent less, and the
    /// recruiter's range of potential is this percent narrower.
    Renowned {
        young_wage_off: u32,
        potential_range_off: u32,
    },
    /// Percentage points added to the chance an injury leaves no after-effect, with or
    /// without a doctor.
    Doctors { spared: u32 },
    /// Percent added to the tie the club's fighters gain with it each week.
    WellKept { ties: u32 },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingData {
    /// Names it in the language files (`building-<key>`).
    pub key: String,
    /// The key of its family, in `families`.
    pub family: String,
    /// Paid when the player decides to build it.
    pub price: u32,
    /// Paid each week once it stands, even into debt.
    pub upkeep: u32,
    /// Weeks of construction before it stands.
    pub weeks: u32,
    /// What its first copy does.
    pub effect: Effect,
}

/// What a building does, at the full share of its first copy; each acts on a rule
/// that already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Effect {
    /// Percent added to each stat's chance to improve at a training session.
    Training(u32),
    /// Percent added to the progression of fighters under 23.
    Youth(u32),
    /// Percentage points taken off the weeks left care keeps, with a doctor only.
    Healing(u32),
    /// Percent added to the form regained at rest.
    Rest(u32),
    /// Morale points gained each week.
    Morale(u32),
    /// Percent off the fighters' upkeep.
    Upkeep(u32),
    /// Morale points before a final or a title defense.
    BigFights(u32),
}

/// What the club's buildings standing do together: each building's effect at the
/// shares of its copies standing, summed by kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LudusEffects {
    pub training: u32,
    pub youth: u32,
    pub healing: u32,
    pub rest: u32,
    pub morale: u32,
    pub upkeep: u32,
    pub big_fights: u32,
    /// The titles' (`Title`), 0 without them.
    pub young_wage_off: u32,
    pub potential_range_off: u32,
    pub after_effects_spared: u32,
    pub ties: u32,
}

impl LudusEffects {
    /// A fighter's weekly upkeep, `usual` without the ludus.
    #[must_use]
    pub fn fighter_upkeep(self, usual: u32) -> u32 {
        percent_of(usual, 100_u32.saturating_sub(self.upkeep))
    }

    /// The recruiter's `scouting`, its range of potential narrowed by the title.
    #[must_use]
    pub fn scouting(self, scouting: Scouting) -> Scouting {
        let off = 100_u32.saturating_sub(self.potential_range_off);
        Scouting {
            potential_range_percent: percent_of(scouting.potential_range_percent, off),
            ..scouting
        }
    }

    /// The tie rules for the club's fighters: `ties` with the weekly gain the title adds.
    #[must_use]
    pub fn ties(self, ties: &TieRules) -> TieRules {
        TieRules {
            weekly: percent_of(ties.weekly, 100 + self.ties),
            ..ties.clone()
        }
    }

    /// Percent off the least wage of a fighter of `age`, under `rules.youth_age`.
    #[must_use]
    pub fn wage_off(self, age: u32, rules: &LudusRules) -> u32 {
        if age <= rules.youth_age {
            self.young_wage_off
        } else {
            0
        }
    }
}

/// Buildings of a family standing that give the club its specialty.
pub const SPECIALTY_BUILDINGS: usize = 3;

/// The club's ludus.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ludus {
    /// Each plot of the plan, row by row from the top left; `None` on one free or not owned.
    pub plots: Vec<Option<Site>>,
    /// Whether the club owns each plot: its starting one, then the parcels bought.
    #[serde(default)]
    pub owned: Vec<bool>,
}

/// A building on a plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    /// Its index in `LudusRules::buildings`.
    pub building: usize,
    /// Weeks of construction left; it stands, and acts, at 0.
    pub weeks_left: u32,
}

/// A decision of the week on the ludus, paid when made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LudusMove {
    /// Starts building this building, by its index, on this free plot.
    Build { plot: usize, building: usize },
    /// Frees this plot, refunding nothing, a construction stopped as well.
    Demolish(usize),
    /// Buys this plot, next to one owned.
    BuyParcel(usize),
}

impl Ludus {
    /// A new club's ludus: its starting plot, free.
    #[must_use]
    pub fn new(rules: &LudusRules) -> Self {
        let cells = rules.plot_count();
        let mut owned = vec![false; cells];
        if let Some(start) = owned.get_mut(usize::try_from(rules.start).unwrap_or(usize::MAX)) {
            *start = true;
        }
        Self {
            plots: vec![None; cells],
            owned,
        }
    }

    /// The price of the next parcel; `None` once all are bought.
    #[must_use]
    pub fn parcel_price(&self, rules: &LudusRules) -> Option<u32> {
        let bought = self.owned.iter().filter(|&&o| o).count().saturating_sub(1);
        rules.parcel_prices.get(bought).copied()
    }

    /// Whether `plot` is a parcel to buy: not owned, next to a plot owned, side by side
    /// or one above the other.
    #[must_use]
    pub fn buyable(&self, plot: usize, rules: &LudusRules) -> bool {
        let columns = usize::try_from(rules.columns).unwrap_or(1).max(1);
        let owned = |p: usize| self.owned.get(p).copied().unwrap_or(false);
        let column = plot % columns;
        let above = plot.checked_sub(columns);
        let left = plot.checked_sub(1).filter(|_| column > 0);
        let right = (column + 1 < columns).then_some(plot + 1);
        let next = [above, Some(plot + columns), left, right];
        matches!(self.owned.get(plot), Some(false)) && next.into_iter().flatten().any(owned)
    }

    /// Copies of `building`, built or being built.
    #[must_use]
    pub fn copies(&self, building: usize) -> usize {
        self.plots
            .iter()
            .flatten()
            .filter(|s| s.building == building)
            .count()
    }

    /// Buildings of the family `family` (its key) standing, copies included; one
    /// being built does not count.
    #[must_use]
    pub fn family_standing(&self, family: &str, rules: &LudusRules) -> usize {
        self.plots
            .iter()
            .flatten()
            .filter(|s| s.weeks_left == 0)
            .filter(|s| {
                rules
                    .buildings
                    .get(s.building)
                    .is_some_and(|b| b.family == family)
            })
            .count()
    }

    /// The families whose title the club holds: `SPECIALTY_BUILDINGS` of them standing.
    pub fn titles<'a>(&self, rules: &'a LudusRules) -> impl Iterator<Item = &'a Family> {
        let standing: Vec<bool> = rules
            .families
            .iter()
            .map(|f| self.family_standing(&f.key, rules) >= SPECIALTY_BUILDINGS)
            .collect();
        rules
            .families
            .iter()
            .zip(standing)
            .filter_map(|(f, s)| s.then_some(f))
    }

    /// What its buildings standing do, and its titles; one being built does nothing.
    #[must_use]
    pub fn effects(&self, rules: &LudusRules) -> LudusEffects {
        let mut total = LudusEffects::default();
        for family in self.titles(rules) {
            match family.title {
                Title::Renowned {
                    young_wage_off,
                    potential_range_off,
                } => {
                    total.young_wage_off += young_wage_off;
                    total.potential_range_off += potential_range_off;
                }
                Title::Doctors { spared } => total.after_effects_spared += spared,
                Title::WellKept { ties } => total.ties += ties,
            }
        }
        for (b, data) in rules.buildings.iter().enumerate() {
            let standing = self
                .plots
                .iter()
                .flatten()
                .filter(|s| s.building == b && s.weeks_left == 0)
                .count();
            let share = rules.copy_percents.iter().take(standing).sum();
            let (field, value) = match data.effect {
                Effect::Training(v) => (&mut total.training, v),
                Effect::Youth(v) => (&mut total.youth, v),
                Effect::Healing(v) => (&mut total.healing, v),
                Effect::Rest(v) => (&mut total.rest, v),
                Effect::Morale(v) => (&mut total.morale, v),
                Effect::Upkeep(v) => (&mut total.upkeep, v),
                Effect::BigFights(v) => (&mut total.big_fights, v),
            };
            *field += percent_of(value, share);
        }
        total
    }

    /// Which copy of its building the one on `plot` is, from 0, in the order of the
    /// plots; `None` on a free plot. Its share of the effect is
    /// `LudusRules::copy_percents` at that rank.
    #[must_use]
    pub fn copy_rank(&self, plot: usize) -> Option<usize> {
        let site = self.plots.get(plot).copied().flatten()?;
        let before = self.plots[..plot].iter().flatten();
        Some(before.filter(|s| s.building == site.building).count())
    }

    /// What `m` costs; `None` if it may not be made now: a building on a plot not
    /// owned or not free, past its most copies, a parcel not next to the club's plots
    /// or when none is left, a plot to demolish with nothing on it.
    #[must_use]
    pub fn cost(&self, m: LudusMove, rules: &LudusRules) -> Option<u32> {
        match m {
            LudusMove::Build { plot, building } => {
                let data = rules.buildings.get(building)?;
                let owned = self.owned.get(plot).copied().unwrap_or(false);
                let free = owned && matches!(self.plots.get(plot), Some(None));
                (free && self.copies(building) < rules.copy_percents.len()).then_some(data.price)
            }
            LudusMove::Demolish(plot) => self.plots.get(plot)?.map(|_| 0),
            LudusMove::BuyParcel(plot) => self
                .buyable(plot, rules)
                .then(|| self.parcel_price(rules))
                .flatten(),
        }
    }

    /// Makes `m` if it may be made with `money`; returns what it cost.
    pub fn make(&mut self, m: LudusMove, money: i64, rules: &LudusRules) -> Option<u32> {
        let cost = self.cost(m, rules).filter(|&c| i64::from(c) <= money)?;
        match m {
            LudusMove::Build { plot, building } => {
                self.plots[plot] = Some(Site {
                    building,
                    weeks_left: rules.buildings[building].weeks,
                });
            }
            LudusMove::Demolish(plot) => self.plots[plot] = None,
            LudusMove::BuyParcel(plot) => self.owned[plot] = true,
        }
        Some(cost)
    }

    /// A rival club's move this week toward its wealth's plan (`RivalPlans`), with
    /// `money`, keeping `reserve`: the first building of the plan it lacks, on its first
    /// free plot, or else the first parcel it may buy; `None` when the plan is done or
    /// the move would eat into the reserve. Never demolishes.
    #[must_use]
    pub fn rival_move(
        &self,
        wealth: Wealth,
        (money, reserve): (i64, i64),
        rules: &LudusRules,
    ) -> Option<LudusMove> {
        let plan = rules.rival_plans.get(wealth);
        let wanted = plan.iter().enumerate().find_map(|(k, key)| {
            let building = rules.buildings.iter().position(|b| &b.key == key)?;
            let asked = plan[..=k].iter().filter(|&other| other == key).count();
            (self.copies(building) < asked).then_some(building)
        })?;
        let free = (0..self.plots.len())
            .find(|&p| self.owned.get(p).copied().unwrap_or(false) && self.plots[p].is_none());
        let m = match free {
            Some(plot) => LudusMove::Build {
                plot,
                building: wanted,
            },
            None => LudusMove::BuyParcel((0..self.plots.len()).find(|&p| self.buyable(p, rules))?),
        };
        let cost = i64::from(self.cost(m, rules)?);
        (money - cost >= reserve).then_some(m)
    }

    /// The upkeep of the buildings standing, then a week of work on each construction;
    /// returns the upkeep and the plots whose construction ended this week.
    pub fn week(&mut self, rules: &LudusRules) -> (u32, Vec<usize>) {
        let mut upkeep = 0;
        let mut finished = Vec::new();
        for (i, site) in self.plots.iter_mut().enumerate() {
            let Some(site) = site else { continue };
            if site.weeks_left == 0 {
                let cost = rules.buildings.get(site.building).map_or(0, |b| b.upkeep);
                upkeep += cost;
            } else {
                site.weeks_left -= 1;
                if site.weeks_left == 0 {
                    finished.push(i);
                }
            }
        }
        (upkeep, finished)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plan of two rows of two, starting at the top left.
    fn rules() -> LudusRules {
        let building = |key: &str, price, weeks| BuildingData {
            key: key.to_owned(),
            family: "entrainement".to_owned(),
            price,
            upkeep: 10,
            weeks,
            effect: Effect::Training(10),
        };
        LudusRules {
            columns: 2,
            rows: 2,
            start: 0,
            parcel_prices: vec![100, 300],
            copy_percents: vec![100, 60],
            youth_age: 22,
            families: vec![Family {
                key: "entrainement".to_owned(),
                specialty: "ecole".to_owned(),
                title: Title::WellKept { ties: 100 },
            }],
            buildings: vec![building("a", 50, 2), building("b", 80, 0)],
            rival_plans: RivalPlans {
                poor: vec!["b".to_owned(), "b".to_owned(), "a".to_owned()],
                modest: Vec::new(),
                rich: Vec::new(),
            },
        }
    }

    #[test]
    fn builds_pays_and_stands_after_its_weeks() {
        let rules = rules();
        let mut ludus = Ludus::new(&rules);
        let build = |plot| LudusMove::Build { plot, building: 0 };
        assert_eq!(ludus.make(build(0), 49, &rules), None);
        assert_eq!(ludus.make(build(0), 50, &rules), Some(50));
        // Not on a plot taken, nor one not owned, nor one missing.
        assert_eq!(ludus.make(build(0), 1000, &rules), None);
        assert_eq!(ludus.make(build(1), 1000, &rules), None);
        assert_eq!(ludus.make(build(4), 1000, &rules), None);
        // No upkeep while it is built.
        assert_eq!(ludus.week(&rules), (0, vec![]));
        assert_eq!(ludus.family_standing("entrainement", &rules), 0);
        assert_eq!(ludus.week(&rules), (0, vec![0]));
        assert_eq!(ludus.week(&rules), (10, vec![]));
        assert_eq!(ludus.family_standing("entrainement", &rules), 1);
        assert_eq!(ludus.family_standing("soins", &rules), 0);
        // A building of no weeks stands at once.
        ludus.make(LudusMove::Demolish(0), 0, &rules).unwrap();
        ludus
            .make(
                LudusMove::Build {
                    plot: 0,
                    building: 1,
                },
                80,
                &rules,
            )
            .unwrap();
        assert_eq!(ludus.week(&rules), (10, vec![]));
    }

    #[test]
    fn parcels_next_to_the_plots_owned_are_sold_dearer_each() {
        let rules = rules();
        let mut ludus = Ludus::new(&rules);
        let buy = LudusMove::BuyParcel;
        // Not the plot owned, nor the corner facing it.
        assert!(!ludus.buyable(0, &rules) && !ludus.buyable(3, &rules));
        assert!(ludus.buyable(1, &rules) && ludus.buyable(2, &rules));
        assert_eq!(ludus.make(buy(3), 1000, &rules), None);
        assert_eq!(ludus.make(buy(1), 99, &rules), None);
        assert_eq!(ludus.make(buy(1), 100, &rules), Some(100));
        assert!(ludus.buyable(3, &rules));
        assert_eq!(ludus.make(buy(3), 300, &rules), Some(300));
        // No price left.
        assert_eq!(ludus.parcel_price(&rules), None);
        assert_eq!(ludus.make(buy(2), 1000, &rules), None);
    }

    #[test]
    fn copies_are_capped_and_ranked_in_plan_order() {
        let mut rules = rules();
        rules.parcel_prices = vec![0, 0, 0];
        let mut ludus = Ludus::new(&rules);
        for plot in 1..4 {
            ludus.make(LudusMove::BuyParcel(plot), 0, &rules).unwrap();
        }
        let build = |plot| LudusMove::Build { plot, building: 0 };
        ludus.make(build(0), 1000, &rules).unwrap();
        ludus.make(build(1), 1000, &rules).unwrap();
        assert_eq!(ludus.make(build(2), 1000, &rules), None);
        // Demolishing frees a copy, for nothing back.
        assert_eq!(ludus.make(LudusMove::Demolish(1), 0, &rules), Some(0));
        assert_eq!(ludus.make(LudusMove::Demolish(1), 0, &rules), None);
        assert_eq!(ludus.make(build(2), 1000, &rules), Some(50));
        assert_eq!(ludus.copy_rank(0), Some(0));
        assert_eq!(ludus.copy_rank(1), None);
        assert_eq!(ludus.copy_rank(2), Some(1));
    }

    #[test]
    fn effects_add_the_shares_of_the_copies_standing() {
        let mut rules = rules();
        rules.parcel_prices = vec![0, 0, 0];
        let mut ludus = Ludus::new(&rules);
        for plot in 1..4 {
            ludus.make(LudusMove::BuyParcel(plot), 0, &rules).unwrap();
        }
        // Two copies of a, Training(10), built in 2 weeks; b stands at once.
        ludus
            .make(
                LudusMove::Build {
                    plot: 0,
                    building: 0,
                },
                1000,
                &rules,
            )
            .unwrap();
        ludus
            .make(
                LudusMove::Build {
                    plot: 1,
                    building: 0,
                },
                1000,
                &rules,
            )
            .unwrap();
        assert_eq!(ludus.effects(&rules), LudusEffects::default());
        ludus.week(&rules);
        ludus.week(&rules);
        assert_eq!(ludus.effects(&rules).training, 16);
        ludus
            .make(
                LudusMove::Build {
                    plot: 2,
                    building: 1,
                },
                1000,
                &rules,
            )
            .unwrap();
        assert_eq!(ludus.effects(&rules).training, 26);
    }

    #[test]
    fn three_buildings_of_a_family_standing_give_its_title() {
        let mut rules = rules();
        rules.parcel_prices = vec![0, 0, 0];
        let mut ludus = Ludus::new(&rules);
        for plot in 1..4 {
            ludus.make(LudusMove::BuyParcel(plot), 0, &rules).unwrap();
        }
        let build = |plot, building| LudusMove::Build { plot, building };
        ludus.make(build(0, 1), 1000, &rules).unwrap();
        ludus.make(build(1, 1), 1000, &rules).unwrap();
        assert_eq!(ludus.titles(&rules).count(), 0);
        // A third one being built does not count yet.
        ludus.make(build(2, 0), 1000, &rules).unwrap();
        assert_eq!(ludus.effects(&rules).ties, 0);
        ludus.week(&rules);
        ludus.week(&rules);
        assert_eq!(ludus.titles(&rules).count(), 1);
        assert_eq!(ludus.effects(&rules).ties, 100);
        let ties = TieRules {
            weekly: 3,
            decay: 1,
            released: 0,
            sold: 0,
            refuses_below: 0,
            refusal_percent: 0,
        };
        assert_eq!(ludus.effects(&rules).ties(&ties).weekly, 6);
        // Lost with one of them.
        ludus.make(LudusMove::Demolish(0), 0, &rules).unwrap();
        assert_eq!(ludus.titles(&rules).count(), 0);
    }

    #[test]
    fn a_parcel_touches_a_plot_owned_without_wrapping_round_a_row() {
        let mut rules = rules();
        (rules.columns, rules.rows) = (3, 3);
        let buyable = |start| {
            let rules = LudusRules {
                start,
                ..rules.clone()
            };
            let ludus = Ludus::new(&rules);
            assert_eq!(ludus.plots.len(), 9);
            (0..9)
                .filter(|&p| ludus.buyable(p, &rules))
                .collect::<Vec<_>>()
        };
        assert_eq!(buyable(4), vec![1, 3, 5, 7]);
        // The end of a row is not next to the start of the following one.
        assert_eq!(buyable(2), vec![1, 5]);
        assert_eq!(buyable(3), vec![0, 4, 6]);
    }

    #[test]
    fn a_title_gives_its_effects() {
        let mut rules = rules();
        rules.parcel_prices = vec![0, 0, 0];
        rules.families[0].title = Title::Renowned {
            young_wage_off: 20,
            potential_range_off: 25,
        };
        let mut ludus = Ludus::new(&rules);
        for plot in 1..4 {
            ludus.make(LudusMove::BuyParcel(plot), 0, &rules).unwrap();
        }
        for (plot, building) in [(0, 1), (1, 1), (2, 0)] {
            ludus
                .make(LudusMove::Build { plot, building }, 1000, &rules)
                .unwrap();
        }
        ludus.week(&rules);
        ludus.week(&rules);
        let effects = ludus.effects(&rules);
        assert_eq!(effects.young_wage_off, 20);
        assert_eq!(
            (effects.wage_off(22, &rules), effects.wage_off(23, &rules)),
            (20, 0)
        );
        let scouting = Scouting {
            revealed_per_week: 1,
            range_width_percent: 100,
            potential_range_percent: 40,
            personality: false,
            ease: false,
        };
        assert_eq!(effects.scouting(scouting).potential_range_percent, 30);
        // The same three buildings under a doctors' title.
        rules.families[0].title = Title::Doctors { spared: 15 };
        assert_eq!(ludus.effects(&rules).after_effects_spared, 15);
    }

    #[test]
    fn a_rival_follows_its_plan_buying_room_and_keeping_its_reserve() {
        let rules = rules();
        let mut ludus = Ludus::new(&rules);
        let wealth = Wealth::Poor;
        assert_eq!(ludus.rival_move(wealth, (100, 21), &rules), None);
        let first = ludus.rival_move(wealth, (100, 20), &rules);
        assert_eq!(
            first,
            Some(LudusMove::Build {
                plot: 0,
                building: 1
            })
        );
        ludus.make(first.unwrap(), 100, &rules).unwrap();
        // No free plot: the first parcel next to its own.
        let second = ludus.rival_move(wealth, (1000, 0), &rules);
        assert_eq!(second, Some(LudusMove::BuyParcel(1)));
        ludus.make(second.unwrap(), 1000, &rules).unwrap();
        // The second copy of b, then a.
        let third = ludus.rival_move(wealth, (1000, 0), &rules);
        assert_eq!(
            third,
            Some(LudusMove::Build {
                plot: 1,
                building: 1
            })
        );
        ludus.make(third.unwrap(), 1000, &rules).unwrap();
        ludus.make(LudusMove::BuyParcel(2), 1000, &rules).unwrap();
        let fourth = ludus.rival_move(wealth, (1000, 0), &rules);
        assert_eq!(
            fourth,
            Some(LudusMove::Build {
                plot: 2,
                building: 0
            })
        );
        ludus.make(fourth.unwrap(), 1000, &rules).unwrap();
        assert_eq!(ludus.rival_move(wealth, (1000, 0), &rules), None);
    }
}
