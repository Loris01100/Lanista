//! The whole game: the player's club, the colosseums, the rival clubs, the market and the week
//! to play. One week is one call to [`next_week`]; the interface only builds [`Decisions`] and
//! reads the state.

use std::collections::BTreeMap;

use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::calendar::Date;
use crate::colosseum::{Colosseum, ColosseumId, Contender, Continent, Odds, Rosters, TitleNews};
use crate::design_data::DesignData;
use crate::economy::{Contract, Terms, Wealth};
use crate::fighter::appearance::UNDYED;
use crate::fighter::care::CareRules;
use crate::fighter::career::{
    Activity, CareerFighter, Duty, Orders, Status, WeekPlan, ordered_plan,
};
use crate::fighter::equipment::Refused;
use crate::fighter::fame::{Fame, FightResult};
use crate::fighter::percent_of;
use crate::fighter::traits::Trait;
use crate::journal::Journal;
use crate::ludus::Ludus;
use crate::market::{Move, SaleOffer, Target, value};
use crate::names::ClubName;
use crate::relations::{Club, Reason, Relation, Standing, StandingRules, TieRules};
use crate::rivals::{self, Rival, RivalId, Venue};
use crate::staff::{
    self, Candidate, DoctorRules, Medicine, RecruiterRules, Scouting, Staff, StaffEffects,
    StaffMove, TrainerRules,
};

mod clubs;
mod colosseums;
mod melee;
mod opening;
mod outsiders;
mod transfers;
mod week;

use outsiders::OutsiderPlans;

pub use week::{Decisions, WeekSummary, next_week};

const REST: WeekPlan = WeekPlan {
    activity: Activity::Rest,
    care: false,
    refused: Refused::NONE,
    loadout: 0,
    focus: None,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameState {
    /// The player's club's name, chosen or drawn at the start; no rival club takes it.
    pub name: ClubName,
    /// The key of the culture its name is of, in `data/names.ron`.
    pub culture: String,
    /// Its colour, an index in `AppearanceRules::tunics` chosen at the start: its fighters
    /// wear it, and no rival club has it.
    pub tunic: u32,
    /// Number of the next week to play, from 1.
    pub week: u64,
    /// The club's money; below 0 when upkeep ran it into debt.
    pub money: i64,
    /// Chosen at the start, then changing with the money at each off-season
    /// (`Wealth::next`).
    pub wealth: Wealth,
    /// The club's home, chosen at the start: registering elsewhere costs the journey.
    pub continent: Continent,
    /// The player's club; a fighter's index is its place here. One who leaves keeps
    /// its place, with its status.
    pub fighters: Vec<CareerFighter>,
    /// In the order of `data/world.ron`.
    pub colosseums: Vec<Colosseum>,
    /// The rival clubs and their fighters, drawn when the world opens.
    pub rivals: Vec<Rival>,
    /// Everyone who came to the market, signed for nothing. The free agents are those
    /// still active, never fewer than `MarketRules::min_free_agents` at the start of a
    /// week; like the clubs' fighters, one who leaves keeps its place, with its status:
    /// `Sold` once signed, as a moved entry (`CareerFighter::moved_to`), `Retired` if it
    /// gave up waiting for a club.
    #[serde(with = "crate::fighter::career::entries")]
    pub free_agents: Vec<CareerFighter>,
    /// The club's fighters on the transfer list, by index: they fight on for the club
    /// until the player accepts an offer.
    pub transfer_list: Vec<usize>,
    /// The club's fighters not for sale, by index: no rival club offers for them.
    pub kept: Vec<usize>,
    /// The rival clubs' offers for the club's fighters, open this week.
    pub sale_offers: Vec<SaleOffer>,
    /// The price a rival club asked instead of the player's last offer, open this week.
    pub counter_offer: Option<(RivalId, u32)>,
    pub staff: Staff,
    /// The staff candidates on the market, for the club and the rival clubs alike;
    /// one hired leaves it.
    pub staff_market: Vec<Candidate>,
    /// Its plots and their buildings.
    pub ludus: Ludus,
    /// What happened in the world, oldest first, over the last `WorldRules::news_weeks`.
    pub news: Vec<News>,
    /// Each rival club's relation with the player's club, by its index; a club
    /// missing has a relation of 0.
    pub relations: BTreeMap<usize, Relation>,
    /// The club's weeks, as its screen tells them again.
    pub journal: Journal,
    /// The last `CareerFighter::id` given.
    pub last_fighter_id: u64,
    /// The free agents offered as the club's first fighter, one of each class, by
    /// index (`found`); empty once one is picked, or in a game started with its own.
    pub starters: Vec<usize>,
    /// The only source of chance after the start: same seed and decisions, same game.
    pub rng: ChaCha8Rng,
}

impl GameState {
    /// The terms `fighter` asks for (`ContractRules::asked_terms`).
    #[must_use]
    pub fn asked_terms(fighter: &CareerFighter, data: &DesignData) -> Terms {
        let economy = &data.economy;
        economy.contracts.asked_terms(fighter, &economy.market)
    }

    /// The contract `fighter` signs with the club this week on its asked terms.
    #[must_use]
    pub fn contract_for(&self, fighter: &CareerFighter, data: &DesignData) -> Contract {
        Self::asked_terms(fighter, data).signed(self.date(data).season)
    }

    /// Every fighter in the game, for the colosseums.
    #[must_use]
    pub fn rosters(&self) -> Rosters<'_> {
        Rosters {
            club: &self.fighters,
            rivals: &self.rivals,
            free_agents: &self.free_agents,
        }
    }

    /// The free agents on the market: neither signed, retired nor dead.
    #[must_use]
    pub fn available_free_agents(&self) -> usize {
        self.free_agents
            .iter()
            .filter(|f| f.status == Status::Active)
            .count()
    }

    /// Where `contender` fights now: itself, or where it went by its moved entries.
    #[must_use]
    pub fn whereabouts(&self, contender: Contender) -> Contender {
        let mut here = contender;
        while let Some(to) = self.rosters().fighter(here).and_then(|f| f.moved_to) {
            here = to;
        }
        here
    }

    /// Gives the Elo and titles of `from` to `to` in every colosseum: the same fighter,
    /// gone to another club or to the market. A rival club's fighter or a free agent
    /// leaves only a moved entry behind; the player's club keeps its own whole. Gone
    /// from a club, its tie with it moves by `TieRules::released` to the market, by
    /// `sold` to another club. Gone to a club of another continent than the one it is
    /// on, it travels there the next week (`CareerFighter::homebound`); a free agent
    /// stays where it is. It wears the colour of the club it joins, none on the market.
    fn transfer(&mut self, from: Contender, to: Contender, rules: &TieRules) {
        for colosseum in &mut self.colosseums {
            colosseum.transfer(from, to);
        }
        let home = match to {
            Contender::Club(_) => Some(self.continent),
            Contender::Rival(to) => self.rivals.get(to.club).map(|r| r.continent),
            Contender::FreeAgent(_) => None,
        };
        let tunic = match to {
            Contender::Club(_) => self.tunic,
            Contender::Rival(to) => self.rivals.get(to.club).map_or(UNDYED, |r| r.tunic),
            Contender::FreeAgent(_) => UNDYED,
        };
        let club = match from {
            Contender::Club(_) => Some(Club::Player),
            Contender::Rival(id) => Some(Club::Rival(id.club)),
            Contender::FreeAgent(_) => None,
        };
        let arrived = match to {
            Contender::Club(i) => self.fighters.get_mut(i),
            Contender::Rival(to) => self
                .rivals
                .get_mut(to.club)
                .and_then(|r| r.fighters.get_mut(to.fighter)),
            Contender::FreeAgent(a) => self.free_agents.get_mut(a),
        };
        if let Some(fighter) = arrived {
            fighter.appearance.wear(tunic);
            fighter.homebound = home.is_some_and(|home| !fighter.is_on(home));
            if let Some(club) = club {
                let points = match to {
                    Contender::FreeAgent(_) => rules.released,
                    _ => rules.sold,
                };
                fighter.change_tie(club, points);
            }
        }
        let left = match from {
            Contender::Club(_) => None,
            Contender::Rival(id) => self
                .rivals
                .get_mut(id.club)
                .and_then(|r| r.fighters.get_mut(id.fighter)),
            Contender::FreeAgent(a) => self.free_agents.get_mut(a),
        };
        if let Some(fighter) = left {
            *fighter = fighter.moved(to);
        }
    }

    /// The rival fighters' and the free agents' plans; in the season's opening week,
    /// each one that would fight a duel enters that colosseum's melee instead.
    fn outsider_plans(&self, data: &DesignData) -> OutsiderPlans {
        let mut plans = OutsiderPlans {
            rivals: self.rival_plans(data),
            free_agents: self.free_agent_plans(data),
        };
        if self.opens_season(data) {
            for plan in plans
                .rivals
                .iter_mut()
                .flatten()
                .chain(&mut plans.free_agents)
            {
                if let Activity::Fight(id) = plan.activity {
                    plan.activity = Activity::Melee(id);
                }
            }
        }
        plans
    }

    /// Whether the week to play opens the season: each colosseum's melee, which makes
    /// the season's first ranking.
    #[must_use]
    pub fn opens_season(&self, data: &DesignData) -> bool {
        self.date(data).opens_season()
    }

    /// Each colosseum's [`Odds`], in their order, as the week starts.
    fn odds(&self, data: &DesignData) -> Vec<Odds> {
        let rosters = self.rosters();
        self.colosseums
            .iter()
            .map(|c| c.odds(rosters, &data.world))
            .collect()
    }

    /// Each colosseum as `contender` sees it, in their order: the chance Elo gives it
    /// there (`odds`, see `Colosseum::chance`), and the fee from `here`, the continent it
    /// is on, the journey included (`None`: on every continent, it travels for nothing);
    /// whether `fighter`, the contender, finds its lucky floor there, or a fighter it
    /// bears a grudge against in the ranking.
    fn venues(
        &self,
        odds: &[Odds],
        (contender, fighter): (Contender, &CareerFighter),
        here: Option<Continent>,
        data: &DesignData,
    ) -> Vec<Venue> {
        let world = &data.world;
        let rosters = self.rosters();
        odds.iter()
            .zip(&world.colosseums)
            .zip(&self.colosseums)
            .map(|((odds, rules), colosseum)| {
                let home = here.is_none_or(|here| here == rules.continent);
                (odds, rules, colosseum, home)
            })
            .map(|(odds, rules, colosseum, home)| Venue {
                chance: odds.chance(contender),
                fee: rules
                    .purses
                    .entry_fee
                    .saturating_add(if home { 0 } else { world.travel_fee }),
                home,
                lucky: fighter.has(Trait::Superstitious)
                    && fighter.lucky_floor == Some(rules.arena),
                revenge: colosseum.ranking.iter().any(|r| {
                    rosters
                        .fighter(r.contender)
                        .is_some_and(|o| fighter.bears_grudge(o.id))
                }),
            })
            .collect()
    }

    /// The rival fighter `id`.
    #[must_use]
    pub fn rival_fighter(&self, id: RivalId) -> Option<&CareerFighter> {
        self.rivals.get(id.club)?.fighters.get(id.fighter)
    }

    /// Each rival fighter's plan this week, by club, from its club's rules
    /// (`rivals::plan`) where it is ([`located`]): it goes home rather than train
    /// abroad. Each club's money, but the week's upkeep, goes to its fighters in roster
    /// order.
    #[must_use]
    pub fn rival_plans(&self, data: &DesignData) -> Vec<Vec<WeekPlan>> {
        let odds = self.odds(data);
        self.rivals
            .iter()
            .enumerate()
            .map(|(club, rival)| {
                let upkeep = i64::try_from(rival.active()).unwrap_or(i64::MAX);
                let each = rival
                    .ludus
                    .effects(&data.ludus)
                    .fighter_upkeep(data.economy.upkeep);
                let mut left = rival.money - upkeep * i64::from(each);
                let profile = Some(rival.rules(data));
                (0..)
                    .zip(&rival.fighters)
                    .map(|(fighter, f)| match profile {
                        Some(profile) if f.status == Status::Active => {
                            let me = Contender::Rival(RivalId { club, fighter });
                            let home = rival.continent;
                            let here = f.location.unwrap_or(home);
                            let venues = self.venues(&odds, (me, f), Some(here), data);
                            let rules = (profile, &rival.staff, true);
                            let mut plan = rivals::plan(f, &venues, &mut left, rules, data);
                            if plan.activity == Activity::Train && here != home {
                                plan.activity = Activity::Travel(home);
                            }
                            located(plan, f, home, data)
                        }
                        _ => REST,
                    })
                    .collect()
            })
            .collect()
    }

    /// Each free agent's plan this week, in market order: it plays by the free agents'
    /// profile (`WorldRules::free_agents`) as a manager without money, so it fights
    /// only where entry is free on the continent it is on, to show its worth, and is
    /// neither trained nor cared for (`rivals::plan`).
    #[must_use]
    pub fn free_agent_plans(&self, data: &DesignData) -> Vec<WeekPlan> {
        let profile = data.world.profiles.get(data.world.free_agents);
        let odds = self.odds(data);
        (0..)
            .zip(&self.free_agents)
            .map(|(a, f)| {
                if f.status != Status::Active {
                    return REST;
                }
                let venues = self.venues(&odds, (Contender::FreeAgent(a), f), f.location, data);
                rivals::plan(
                    f,
                    &venues,
                    &mut 0,
                    (profile, &Staff::default(), false),
                    data,
                )
            })
            .collect()
    }

    /// Season, week of the season and so phase of the week to play.
    #[must_use]
    pub fn date(&self, data: &DesignData) -> Date {
        Date::of(self.week, &data.calendar)
    }

    /// Fighters neither retired, dead nor gone.
    #[must_use]
    pub fn active_fighters(&self) -> usize {
        self.fighters
            .iter()
            .filter(|f| f.status == Status::Active)
            .count()
    }

    /// Whether the club's fighter `i` leaves at the end of the week about to be played,
    /// its contract over at the start of the off-season (`transfers::contracts_end`).
    #[must_use]
    pub fn contract_ends_this_week(&self, i: usize, data: &DesignData) -> bool {
        let season = self.date(data).season;
        clubs::off_season_starts(self, data)
            && self.fighters.get(i).is_some_and(|f| {
                f.status == Status::Active && f.contract.is_some_and(|c| c.ends <= season)
            })
    }

    /// Whether the club has a place for one more fighter in activity.
    #[must_use]
    pub fn can_hire(&self, data: &DesignData) -> bool {
        u32::try_from(self.active_fighters()).is_ok_and(|n| n < data.economy.max_fighters)
    }

    /// The fame of the club's most famous fighter in activity.
    #[must_use]
    pub fn club_fame(&self) -> Fame {
        self.fighters
            .iter()
            .filter(|f| f.status == Status::Active)
            .map(|f| f.fame)
            .max_by_key(|f| f.value())
            .unwrap_or_default()
    }

    /// The suggested plans of every fighter this week, their orders kept, and no
    /// market move.
    #[must_use]
    pub fn suggested_decisions(&self, data: &DesignData) -> Decisions {
        Decisions {
            plans: (0..self.fighters.len())
                .map(|i| self.suggested_plan(i, data))
                .collect(),
            orders: self.fighters.iter().map(|f| f.orders).collect(),
            ..Decisions::default()
        }
    }

    /// The suggested decisions, and every free agent asked to sign on its own terms
    /// until the club is full: a club that stays in activity over the seasons, for the
    /// benches, the tools and the tests that play long games on their own.
    #[must_use]
    pub fn recruiting_decisions(&self, data: &DesignData) -> Decisions {
        Decisions {
            // The club full, or a fighter gone, `may_move` drops the move at its turn.
            moves: (0..self.free_agents.len())
                .map(|a| Move::Sign(a, Self::asked_terms(&self.free_agents[a], data)))
                .filter(|&m| self.may_move(m, data))
                .collect(),
            ..self.suggested_decisions(data)
        }
    }

    /// [`GameState::ordered_plan`] under the club's fighter `i`'s own orders.
    #[must_use]
    pub fn suggested_plan(&self, i: usize, data: &DesignData) -> WeekPlan {
        let orders = self.fighters.get(i).map(|f| f.orders).unwrap_or_default();
        self.ordered_plan(i, orders, data)
    }

    /// `career::ordered_plan` for the club's fighter `i` under `orders`, the fights of
    /// [`Duty::Auto`] in the first colosseum of the club's continent
    /// (`WorldRules::first_colosseum`), the season opened with the melee where it would
    /// have fought, and who defends a title instead of fighting or training in the last
    /// two weeks before its deadline, unless its orders let the title go
    /// (`Orders::forfeit`); all of it where the fighter is ([`located`]).
    #[must_use]
    pub fn ordered_plan(&self, i: usize, orders: Orders, data: &DesignData) -> WeekPlan {
        let Some(fighter) = self.fighters.get(i) else {
            return REST;
        };
        let mut plan = ordered_plan(fighter, orders, self.week);
        if orders.activity == Duty::Auto && plan.activity == Activity::Fight(ColosseumId(0)) {
            plan.activity = Activity::Fight(data.world.first_colosseum(self.continent));
        }
        // The season opens with the melee where it would have fought.
        if let (true, Activity::Fight(id)) = (self.opens_season(data), plan.activity) {
            plan.activity = Activity::Melee(id);
        }
        let defense = self.colosseums.iter().position(|c| {
            c.champion == Some(Contender::Club(i))
                && self.week + 1 >= c.defense_deadline(&data.world)
        });
        if plan.activity != Activity::Rest
            && !orders.forfeit
            && let Some(c) = defense.and_then(|c| u32::try_from(c).ok())
        {
            plan.activity = Activity::TitleFight(ColosseumId(c));
        }
        located(plan, fighter, self.continent, data)
    }

    /// Whether the club's fighter `i` may fight `rival` in colosseum `id` in a
    /// challenge: the rival fighter still fights, is on that colosseum's continent, and
    /// its club accepts the challenge.
    #[must_use]
    pub fn may_challenge(
        &self,
        i: usize,
        id: ColosseumId,
        rival: RivalId,
        data: &DesignData,
    ) -> bool {
        let continent = data.world.continent(id);
        let active = self
            .rival_fighter(rival)
            .is_some_and(|f| f.status == Status::Active && continent.is_some_and(|c| f.is_on(c)));
        let accepts = || {
            let colosseum = usize::try_from(id.0)
                .ok()
                .and_then(|c| self.colosseums.get(c));
            colosseum
                .zip(self.rivals.get(rival.club).map(|r| r.rules(data)))
                .is_some_and(|(colosseum, profile)| {
                    let points = self.standing_rules(rival.club, data).challenge_points;
                    let needed = profile.accept_percent.saturating_sub(points);
                    colosseum.accepts_challenge(rival, i, needed, &data.world)
                })
        };
        active && accepts()
    }

    /// The colosseum and the outsider the club's fighter `i` meets if it fights for the
    /// title of colosseum `id`; `None` if it may not (see `Colosseum::title_opponent`).
    #[must_use]
    pub fn title_opponent(
        &self,
        i: usize,
        id: ColosseumId,
        data: &DesignData,
    ) -> Option<(usize, Contender)> {
        let c = usize::try_from(id.0).ok()?;
        let continent = data.world.continent(id)?;
        let rival =
            self.colosseums
                .get(c)?
                .title_opponent(i, (self.rosters(), continent), &data.world)?;
        Some((c, rival))
    }

    /// The colosseum and the outsiders the club's fighter `i` may meet in a fight, a
    /// title fight or a challenge (`activity`) if the week were played now, one of them
    /// at random; `None` for any other activity. The other club fighters' fights of the
    /// week, and the market, may still change it.
    #[must_use]
    pub fn likely_opponents(
        &self,
        i: usize,
        activity: Activity,
        data: &DesignData,
    ) -> Option<(usize, Vec<Contender>)> {
        if let Activity::TitleFight(id) = activity {
            return self.title_opponent(i, id, data).map(|(c, o)| (c, vec![o]));
        }
        let me = self.fighters.get(i)?;
        let world = (
            self.colosseums.as_slice(),
            self.rivals.as_slice(),
            self.free_agents.as_slice(),
            &data.world,
        );
        let plans = self.outsider_plans(data);
        outsiders::likely_opponents(world, (activity, i, me), &plans, &[])
    }

    /// The price the club of rival fighter `id` first asks: its value at the club's
    /// `sell_percent`. Hidden from the player, who learns it from a counter-offer.
    #[must_use]
    pub fn asking_price(&self, id: RivalId, data: &DesignData) -> Option<u32> {
        let fighter = self
            .rival_fighter(id)
            .filter(|f| f.status == Status::Active && self.may_be_sold(f, data))?;
        let profile = self.rivals.get(id.club)?.rules(data);
        Some(percent_of(
            value(fighter, &data.economy.market),
            profile.sell_percent,
        ))
    }

    /// The price the club of rival fighter `id` first asks the player: its asking price
    /// at its standing's `price_percent`; `None` if it does not trade with the player.
    #[must_use]
    pub fn price_to_player(&self, id: RivalId, data: &DesignData) -> Option<u32> {
        let standing = self.standing_rules(id.club, data);
        standing
            .deals
            .then(|| self.asking_price(id, data))
            .flatten()
            .map(|price| percent_of(price, standing.price_percent))
    }

    /// What rival club `club` thinks of the player's club, from −100 to +100.
    #[must_use]
    pub fn relation(&self, club: usize) -> i32 {
        self.relations.get(&club).map_or(0, |r| r.score)
    }

    #[must_use]
    /// What rival club `club`'s relation comes to: a rival while the rivalry it
    /// declared lasts, whatever its score.
    pub fn standing(&self, club: usize, data: &DesignData) -> Standing {
        if self.is_rival(club) {
            Standing::Rival
        } else {
            data.world.relations.standings.of(self.relation(club))
        }
    }

    /// Whether rival club `club` declared itself the player's rival.
    #[must_use]
    pub fn is_rival(&self, club: usize) -> bool {
        self.relations
            .get(&club)
            .is_some_and(|r| r.rival_since.is_some())
    }

    fn standing_rules<'a>(&self, club: usize, data: &'a DesignData) -> &'a StandingRules {
        data.world
            .relations
            .standings
            .get(self.standing(club, data))
    }

    /// The first week `fighter` may be sold: half a season after it joined its club,
    /// so that no club sells on at once whom it just took in.
    #[must_use]
    pub fn sellable_from(fighter: &CareerFighter, data: &DesignData) -> u64 {
        let half = u64::from(data.calendar.season_weeks() / 2);
        fighter.joined.map_or(0, |week| week + half)
    }

    #[must_use]
    pub fn may_be_sold(&self, fighter: &CareerFighter, data: &DesignData) -> bool {
        self.week >= Self::sellable_from(fighter, data)
    }

    /// Whether rival club `club` has a place for one more fighter in activity.
    #[must_use]
    pub fn rival_has_place(&self, club: usize, data: &DesignData) -> bool {
        self.rivals
            .get(club)
            .filter(|r| r.is_open())
            .and_then(|r| u32::try_from(r.active()).ok())
            .is_some_and(|n| n < data.world.roster.max)
    }

    /// Whether `m` may be made now: the fighter is there, the club has a place to sign,
    /// the money for an offer, the rival club a place and the money for its offer.
    #[must_use]
    pub fn may_move(&self, m: Move, data: &DesignData) -> bool {
        let active = |f: Option<&CareerFighter>| f.is_some_and(|f| f.status == Status::Active);
        let ours = |i: usize| active(self.fighters.get(i));
        match m {
            Move::Observe(Target::FreeAgent(a)) => active(self.free_agents.get(a)),
            Move::Observe(Target::Rival(id)) => active(self.rival_fighter(id)),
            Move::Sign(a, _) => active(self.free_agents.get(a)) && self.can_hire(data),
            Move::Release(i) => ours(i),
            Move::List(i) => {
                ours(i)
                    && self.may_be_sold(&self.fighters[i], data)
                    && !self.transfer_list.contains(&i)
                    && !self.kept.contains(&i)
            }
            Move::Unlist(i) => self.transfer_list.contains(&i),
            Move::Keep(i) => ours(i) && !self.kept.contains(&i) && !self.transfer_list.contains(&i),
            Move::Unkeep(i) => self.kept.contains(&i),
            Move::Renew(i, _) => {
                let season = self.date(data).season;
                ours(i) && self.fighters[i].contract.is_some_and(|c| c.ends <= season)
            }
            Move::AcceptOffer { fighter, rival } => {
                ours(fighter)
                    && self.rival_has_place(rival, data)
                    && self.sale_offers.iter().any(|o| {
                        o.fighter == fighter
                            && o.rival == rival
                            && self.rivals[rival].money >= i64::from(o.price)
                    })
            }
            Move::Offer(id, price) => {
                self.price_to_player(id, data).is_some()
                    && price > 0
                    && i64::from(price) <= self.money
                    && self.can_hire(data)
            }
        }
    }

    #[must_use]
    pub fn trainer(&self) -> Option<&TrainerRules> {
        self.staff.trainer()
    }

    #[must_use]
    pub fn doctor(&self) -> Option<&DoctorRules> {
        self.staff.doctor()
    }

    #[must_use]
    pub fn recruiter(&self) -> Option<&RecruiterRules> {
        self.staff.recruiter()
    }

    /// What the club's trainer, doctor and ludus bring to its fighters' weeks at home:
    /// the ludus's training adds to the trainer's, its healing to the doctor's, with
    /// a doctor only.
    #[must_use]
    pub fn staff_effects(&self, data: &DesignData) -> StaffEffects {
        self.staff.with_ludus(&self.ludus, &data.ludus)
    }

    /// What the club's recruiter shows of the fighters out of the club, a renowned
    /// school's narrowing its range of potential.
    #[must_use]
    pub fn scouting(&self, data: &DesignData) -> Scouting {
        let scouting = self.recruiter().map(|r| r.scouting).unwrap_or_default();
        self.ludus.effects(&data.ludus).scouting(scouting)
    }

    /// Percent off the least wage `fighter` signs or renews with the club for: a
    /// renowned school's young fighters (`LudusEffects::wage_off`).
    #[must_use]
    pub fn wage_off(&self, fighter: &CareerFighter, data: &DesignData) -> u32 {
        let rules = &data.ludus;
        self.ludus.effects(rules).wage_off(fighter.age, rules)
    }

    /// Care prices and effect, set by the doctor.
    #[must_use]
    pub fn care_rules(&self, data: &DesignData) -> CareRules {
        self.staff_effects(data)
            .medicine
            .care_rules(&data.fighter.care)
    }

    /// The price of a training session, set by the trainer.
    #[must_use]
    pub fn training_cost(&self, data: &DesignData) -> u32 {
        self.staff.training_cost(data.economy.training_cost)
    }

    /// Which of the club's fighters `next_week` would cut the week of (the plans of
    /// `decisions`, in club order) for want of money: no care, or rest instead. Paid one
    /// after the other as the week does, the salaries first, after the changes of staff,
    /// then the ludus's moves and the buildings' upkeep, each fighter's upkeep and wage
    /// after its week. The market moves are not counted, nor any fight's earnings, so
    /// that a fight errs on the safe side.
    #[must_use]
    pub fn unpaid(&self, decisions: &Decisions, data: &DesignData) -> Vec<bool> {
        let shares = i64::from(self.salary_shares(data));
        let (mut staff, mut market) = (self.staff.clone(), self.staff_market.clone());
        staff::make_moves(
            &mut staff,
            &mut market,
            &decisions.staff,
            self.money / shares,
        );
        let salaries: i64 = staff.salaries().map(i64::from).sum();
        let mut left = self.money - salaries * shares;
        let mut site = self.ludus.clone();
        for &m in &decisions.ludus {
            left -= site.make(m, left, &data.ludus).map_or(0, i64::from);
        }
        left -= i64::from(site.week(&data.ludus).0);
        let costs = (
            staff.training_cost(data.economy.training_cost),
            staff.with_ludus(&site, &data.ludus).medicine,
        );
        let care = costs.1.care_rules(&data.fighter.care);
        let upkeep = site
            .effects(&data.ludus)
            .fighter_upkeep(data.economy.upkeep);
        self.fighters
            .iter()
            .zip(&decisions.plans)
            .map(|(f, &plan)| {
                if f.status != Status::Active {
                    return false;
                }
                let paid = affordable(plan, f, left, costs, data);
                let activity = cost(paid.activity, f, costs.0, data).unwrap_or(0);
                let care = if paid.care { f.care_cost(&care) } else { 0 };
                let wage = f.contract.unwrap_or_default().wage;
                left -= [activity, care, upkeep, wage]
                    .into_iter()
                    .map(i64::from)
                    .sum::<i64>();
                paid != plan
            })
            .collect()
    }

    /// Whether `m` may be made now: a candidate on the market hired with the money for
    /// a first salary, paid as many times as the club's fighters make it
    /// (`StaffRules::salary_shares`), or a post held emptied.
    #[must_use]
    pub fn may_staff(&self, m: StaffMove, data: &DesignData) -> bool {
        let money = self.money / i64::from(self.salary_shares(data));
        staff::may_make(&self.staff, &self.staff_market, money, m)
    }

    /// How many times the club pays each salary this week, for its fighters in activity.
    #[must_use]
    pub fn salary_shares(&self, data: &DesignData) -> u32 {
        data.economy.staff.salary_shares(self.active_fighters())
    }

    /// The fighter out of the club `target` names.
    fn target_mut(&mut self, target: Target) -> Option<&mut CareerFighter> {
        match target {
            Target::FreeAgent(a) => self.free_agents.get_mut(a),
            Target::Rival(id) => self.rivals.get_mut(id.club)?.fighters.get_mut(id.fighter),
        }
    }
}

/// Something that happened in the world, for the news feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldNews {
    /// The title of the colosseum at this index changed hands.
    Title(usize, TitleNews),
    /// Rival club `buyer` bought `fighter`, champion of the colosseum at index
    /// `colosseum`, for `price`; `fighter` is its place in its former club.
    ChampionBought {
        colosseum: usize,
        fighter: RivalId,
        buyer: usize,
        price: u32,
    },
    /// The rival club at this index closed, ruined.
    Closed(usize),
    /// The rival club at this index was founded.
    Founded(usize),
    /// The rival club at this index declared itself the player's rival (`true`), or
    /// ended its rivalry.
    Rivalry(usize, bool),
    /// A club won the specialty title of the ludus family at this index in
    /// `LudusRules::families`.
    Specialty(Club, usize),
}

/// A world news item of week `week`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct News {
    pub week: u64,
    pub what: WorldNews,
}

/// Rival club `club`'s relation with the player's club moves for `why` this week.
fn relate(state: &mut GameState, club: usize, why: Reason, data: &DesignData) {
    let Some(rival) = state.rivals.get(club) else {
        return;
    };
    let profile = rival.rules(data);
    let relation = state.relations.entry(club).or_default();
    relation.change((state.week, why), profile, &data.world.relations);
}

/// Each fighter's wanted plan, `GameState::suggested_plan` without one, and the colosseum
/// and outsider of its title fight. Title fights are settled before anyone plays, from
/// the rankings as they stand; one the fighter may not have turns into rest, and so does
/// a challenge it may not have. An outsider meets only one of the club's fighters in a
/// title fight or a challenge: the first in club order; the others rest.
fn week_plans(
    state: &GameState,
    decisions: &Decisions,
    data: &DesignData,
) -> (Vec<WeekPlan>, Vec<Option<(usize, Contender)>>) {
    let mut taken = Vec::new();
    (0..state.fighters.len())
        .map(|i| {
            let mut plan = decisions
                .plans
                .get(i)
                .copied()
                .unwrap_or_else(|| state.suggested_plan(i, data));
            if let Some(fighter) = state.fighters.get(i) {
                plan = located(plan, fighter, state.continent, data);
            }
            let mut meeting = match plan.activity {
                Activity::TitleFight(id) => state.title_opponent(i, id, data),
                _ => None,
            };
            let met = match plan.activity {
                Activity::TitleFight(_) => meeting.map(|(_, them)| them),
                Activity::Challenge(_, rival) => Some(Contender::Rival(rival)),
                _ => None,
            };
            let allowed = !met.is_some_and(|them| taken.contains(&them))
                && match plan.activity {
                    Activity::TitleFight(_) => meeting.is_some(),
                    Activity::Challenge(id, rival) => state.may_challenge(i, id, rival, data),
                    Activity::Melee(_) => state.opens_season(data),
                    _ => true,
                };
            if allowed {
                taken.extend(met);
            } else {
                plan.activity = Activity::Rest;
                meeting = None;
            }
            (plan, meeting)
        })
        .unzip()
}

/// What a club pays to register a fighter in colosseum `c`; nothing for a colosseum
/// missing from the data.
fn entry_fee(c: usize, data: &DesignData) -> u32 {
    u32::try_from(c)
        .ok()
        .and_then(|c| data.world.entry_fee(ColosseumId(c)))
        .unwrap_or(0)
}

/// `plan` where `fighter`, of a club of `home`, is: the journey home first once it
/// joined a club of another continent (`CareerFighter::homebound`), the journey to a
/// colosseum's continent before fighting there, rest rather than a journey to where
/// it is; away from home, far from its ludus, rest rather than training, and no care.
#[must_use]
pub fn located(
    mut plan: WeekPlan,
    fighter: &CareerFighter,
    home: Continent,
    data: &DesignData,
) -> WeekPlan {
    let elsewhere = plan
        .activity
        .colosseum()
        .and_then(|id| data.world.continent(id))
        .filter(|&c| !fighter.is_on(c));
    let away = !fighter.is_on(home);
    if fighter.homebound {
        plan.activity = Activity::Travel(home);
    } else if let Some(continent) = elsewhere {
        plan.activity = Activity::Travel(continent);
    } else {
        let idle = match plan.activity {
            Activity::Travel(to) => fighter.is_on(to),
            Activity::Train => away,
            _ => false,
        };
        if idle {
            plan.activity = Activity::Rest;
        }
    }
    plan.care &= !away && !fighter.homebound;
    plan
}

/// What `activity` costs `fighter`'s club, a training session at `training_cost`;
/// `None` for a colosseum missing from the data. The title is fought for free, and
/// the journey to a club just joined is on the club's account already.
fn cost(
    activity: Activity,
    fighter: &CareerFighter,
    training_cost: u32,
    data: &DesignData,
) -> Option<u32> {
    match activity {
        Activity::Rest => Some(0),
        Activity::Train => Some(training_cost),
        Activity::Fight(id) | Activity::Challenge(id, _) | Activity::Melee(id) => {
            data.world.entry_fee(id)
        }
        Activity::TitleFight(id) => data.world.colosseum(id).map(|_| 0),
        Activity::Travel(_) if fighter.homebound => Some(0),
        Activity::Travel(_) => Some(data.world.travel_fee),
    }
}

/// The other side's result in a duel.
fn opposite(result: FightResult) -> FightResult {
    match result {
        FightResult::Won => FightResult::Lost,
        FightResult::Lost | FightResult::GaveUp => FightResult::Won,
        FightResult::Unfinished => FightResult::Unfinished,
    }
}

/// `plan` without what `money` cannot pay for: care first, at the price of the doctor's
/// `medicine`, then the activity at its [`cost`], a training session costing
/// `training_cost`.
fn affordable(
    mut plan: WeekPlan,
    fighter: &CareerFighter,
    money: i64,
    (training_cost, medicine): (u32, Medicine),
    data: &DesignData,
) -> WeekPlan {
    let mut left = money;
    if plan.care {
        let care = medicine.care_rules(&data.fighter.care);
        let cost = i64::from(fighter.care_cost(&care));
        if cost > left {
            plan.care = false;
        } else {
            left -= cost;
        }
    }
    let cost = cost(plan.activity, fighter, training_cost, data);
    // A colosseum missing from the data cannot be entered.

    if cost.is_none_or(|cost| i64::from(cost) > left) {
        plan.activity = Activity::Rest;
    }
    plan
}

#[cfg(test)]
mod tests;
