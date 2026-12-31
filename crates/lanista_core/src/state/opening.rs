//! Opening the world: a new game, the rival clubs, the colosseums and the free agents, and
//! their names.

use std::collections::BTreeMap;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::GameState;
use crate::colosseum::{Colosseum, Contender, Continent};
use crate::design_data::DesignData;
use crate::economy::Wealth;
use crate::fighter::ClassId;
use crate::fighter::appearance::UNDYED;
use crate::fighter::career::{CareerFighter, Status};
use crate::journal::Journal;
use crate::ludus::Ludus;
use crate::market::{self};
use crate::names::{self, ClubName, FighterName};
use crate::rivals::{self, RivalId};
use crate::staff::{self, Staff};

impl GameState {
    /// A new game from `seed` with a modest club in Europe (see `found`) whose first
    /// fighter is the first starter.
    #[must_use]
    pub fn new(seed: u64, data: &DesignData) -> Self {
        let mut state = Self::found(seed, (Wealth::Modest, Continent::Europe), None, data);
        state.pick_starter(state.starters[0], data);
        state
    }

    /// A new game from `seed`: a club of `wealth` at home on `continent` with no
    /// fighter, its wealth's starting money, the rival clubs with their fighters, the
    /// colosseums and the free agents. The club bears `name`, its culture's key,
    /// its name and its colour (`GameState::tunic`) as the player chose them, or else a
    /// name drawn in a culture of its continent once the rival clubs have theirs, and the
    /// first colour. Its first fighter is one of the `starters`, a
    /// free agent of each class drawn by `CareerFighter::random` and of its continent,
    /// chosen with `pick_starter`; the others stay on the market.
    #[must_use]
    pub fn found(
        seed: u64,
        (wealth, continent): (Wealth, Continent),
        chosen: Option<(String, ClubName, u32)>,
        data: &DesignData,
    ) -> Self {
        let rng = ChaCha8Rng::seed_from_u64(seed);
        let mut state = Self::opened(rng, (wealth, continent), chosen, data);
        for (class, class_data) in (0..).zip(&data.classes) {
            let mut agent = CareerFighter::random(&mut state.rng, data);
            agent.class = ClassId(class);
            agent.ease = (data.fighter.ease).random(&mut state.rng, class_data.loadouts.len());
            agent.loadout = agent.preferred_loadout();
            let agent = state.named(agent, Some(continent), data);
            state.starters.push(state.free_agents.len());
            state.free_agents.push(agent);
        }
        state
    }

    /// Signs starter `a` as the club's first fighter, on its asked terms; the other
    /// starters stay free agents. Nothing if `a` is not a starter.
    pub fn pick_starter(&mut self, a: usize, data: &DesignData) {
        if !self.starters.contains(&a) {
            return;
        }
        self.starters.clear();
        let mut agent = self.free_agents[a].clone();
        agent.contract = Some(self.contract_for(&agent, data));
        self.free_agents[a].status = Status::Sold;
        self.fighters.push(agent);
        let to = Contender::Club(self.fighters.len() - 1);
        self.transfer(Contender::FreeAgent(a), to, &data.world.ties);
    }

    fn opened(
        rng: ChaCha8Rng,
        (wealth, continent): (Wealth, Continent),
        chosen: Option<(String, ClubName, u32)>,
        data: &DesignData,
    ) -> Self {
        let (culture, name, tunic) =
            chosen.unwrap_or_else(|| (String::new(), ClubName::default(), UNDYED + 1));
        let mut state = Self {
            name,
            culture,
            tunic,
            week: 1,
            money: i64::from(data.economy.wealth.get(wealth).starting_money),
            wealth,
            continent,
            fighters: Vec::new(),
            colosseums: Vec::new(),
            rivals: Vec::new(),
            free_agents: Vec::new(),
            transfer_list: Vec::new(),
            kept: Vec::new(),
            sale_offers: Vec::new(),
            counter_offer: None,
            staff: Staff::default(),
            staff_market: Vec::new(),
            ludus: Ludus::new(&data.ludus),
            news: Vec::new(),
            relations: BTreeMap::new(),
            journal: Journal::default(),
            last_fighter_id: 0,
            starters: Vec::new(),
            rng,
        };
        state.open_world(data);
        if state.name.name.is_empty() {
            state.name_the_club(data);
        }
        state
    }

    /// Opens the rival clubs and the colosseums of `data` the game does not have yet:
    /// all of them in a new game, those added to `data/world.ron` since an older save.
    /// Rival clubs are drawn up to `clubs.count` (`rivals::random_club`); a new
    /// colosseum with its `residents`, fighters as strong as its prestige shared out
    /// in turn among the rival clubs of its continent (all of them if it has none), all
    /// ranked there; then each new club gets
    /// generated fighters up to `roster.wanted`, ranked nowhere yet. Then brings the free agents up
    /// to their fewest, and the staff candidates up to `StaffMarketRules::candidates`
    /// for each post.
    pub fn open_world(&mut self, data: &DesignData) {
        let drawn = self.rivals.len();
        let count = usize::try_from(data.world.clubs.count).unwrap_or(0);
        while self.rivals.len() < count {
            let club = rivals::random_club(
                &mut self.rng,
                (&self.rivals, (&self.name, self.tunic)),
                data,
            );
            self.rivals.push(club);
        }
        let clubs = self.rivals.len();
        for (c, rules) in data.world.colosseums.iter().enumerate() {
            if c < self.colosseums.len() || clubs == 0 {
                continue;
            }
            let mut homes: Vec<usize> = (0..clubs)
                .filter(|&k| {
                    self.rivals[k].is_open() && self.rivals[k].continent == rules.continent
                })
                .collect();
            if homes.is_empty() {
                homes = (0..clubs).collect();
            }
            let mut ranked = Vec::new();
            for r in 0..usize::try_from(rules.residents).unwrap_or(0) {
                let fighter = CareerFighter::random(&mut self.rng, data);
                let fighter = market::with_prestige(fighter, rules.prestige, data);
                let club = homes[(c + r) % homes.len()];
                let fighter = self.of_club(club, fighter, data);
                let roster = &mut self.rivals[club].fighters;
                ranked.push(RivalId {
                    club,
                    fighter: roster.len(),
                });
                roster.push(fighter);
            }
            let ranked: Vec<_> = ranked
                .into_iter()
                .map(|id| {
                    (
                        Contender::Rival(id),
                        &self.rivals[id.club].fighters[id.fighter],
                    )
                })
                .collect();
            let colosseum = Colosseum::open(&ranked, self.week, &data.world);
            self.colosseums.push(colosseum);
        }
        for club in drawn..self.rivals.len() {
            self.fill_roster(club, data);
        }
        let fewest = usize::try_from(data.economy.market.min_free_agents).unwrap_or(0);
        while self.available_free_agents() < fewest {
            let agent = market::free_agent(&mut self.rng, data);
            let agent = self.named(agent, None, data);
            self.free_agents.push(agent);
        }
        staff::fill_market(&mut self.staff_market, &data.economy.staff, &mut self.rng);
    }

    /// Names the player's club: a culture of its continent, then a name of it that no
    /// open rival club bears.
    fn name_the_club(&mut self, data: &DesignData) {
        let key = rivals::culture_on(&mut self.rng, Some(self.continent), data);
        let Some(culture) = key.and_then(|key| data.culture(&key)) else {
            return;
        };
        let taken: Vec<&ClubName> = self
            .rivals
            .iter()
            .filter(|r| r.is_open())
            .map(|r| &r.name)
            .collect();
        self.name = names::club_name(&mut self.rng, culture, &taken);
        self.culture.clone_from(&culture.key);
    }

    /// Rival club `club` gets generated fighters up to `roster.wanted`, ranked nowhere.
    pub(super) fn fill_roster(&mut self, club: usize, data: &DesignData) {
        let wanted = usize::try_from(data.world.roster.wanted).unwrap_or(0);
        while self.rivals[club].active() < wanted {
            let fighter = CareerFighter::random(&mut self.rng, data);
            let fighter = self.of_club(club, fighter, data);
            self.rivals[club].fighters.push(fighter);
        }
    }

    /// `fighter` as it comes into the world in rival club `club`: named on its continent
    /// (`named`), wearing its colour.
    fn of_club(&mut self, club: usize, fighter: CareerFighter, data: &DesignData) -> CareerFighter {
        let (home, tunic) = (self.rivals[club].continent, self.rivals[club].tunic);
        let mut fighter = self.named(fighter, Some(home), data);
        fighter.appearance.wear(tunic);
        fighter
    }

    /// `fighter` named as it comes into the world: the next `id`, a culture drawn on
    /// `continent` (on any without one, `rivals::culture_on`), then one of its
    /// fighters' names that no fighter in activity bears (`names::fighter_name`); it is
    /// on `continent`, or else its culture's. It wears no club's colour yet.
    pub(super) fn named(
        &mut self,
        mut fighter: CareerFighter,
        continent: Option<Continent>,
        data: &DesignData,
    ) -> CareerFighter {
        self.last_fighter_id += 1;
        fighter.id = self.last_fighter_id;
        fighter.location = continent;
        fighter.appearance.wear(UNDYED);
        let culture = rivals::culture_on(&mut self.rng, continent, data);
        let Some(culture) = culture.and_then(|key| data.culture(&key)) else {
            return fighter;
        };
        fighter.location = Some(continent.unwrap_or(culture.continent));
        let rivals = self.rivals.iter().flat_map(|r| &r.fighters);
        let taken: Vec<&FighterName> = self
            .fighters
            .iter()
            .chain(rivals)
            .chain(&self.free_agents)
            .filter(|f| f.status == Status::Active && f.moved_to.is_none())
            .map(|f| &f.name)
            .collect();
        fighter.name = names::fighter_name(&mut self.rng, culture, &taken);
        fighter.culture.clone_from(&culture.key);
        fighter
    }
}
