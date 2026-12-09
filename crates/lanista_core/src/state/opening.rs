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
use crate::fighter::career::{CareerFighter, Status};
use crate::journal::Journal;
use crate::ludus::Ludus;
use crate::market::{self};
use crate::names::{self, ClubName, FighterName};
use crate::rivals::{self, RivalId};
use crate::staff::{self, Staff};

impl GameState {
    /// A new game from `seed` with a modest club in Europe (see `start`).
    #[must_use]
    pub fn new(seed: u64, data: &DesignData) -> Self {
        Self::start(seed, (Wealth::Modest, Continent::Europe), None, data)
    }

    /// A new game from `seed`: a club of `wealth` at home on `continent` with one
    /// generated fighter, the same one `CareerFighter::random` draws first from that
    /// seed, its wealth's starting money, the rival clubs with their fighters, the
    /// colosseums and the free agents. The club bears `name`, its culture's key and
    /// its name as the player chose them, or else one drawn in a culture of its
    /// continent once the rival clubs have theirs.
    #[must_use]
    pub fn start(
        seed: u64,
        (wealth, continent): (Wealth, Continent),
        name: Option<(String, ClubName)>,
        data: &DesignData,
    ) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let fighters = vec![CareerFighter::random(&mut rng, data)];
        Self::opened(rng, fighters, (wealth, continent), name, data)
    }

    /// A new game as `start` makes it, but with no fighter: the club's first is one of
    /// the `starters`, a free agent of each class drawn like `start`'s fighter and of
    /// its continent, chosen with `pick_starter`; the others stay on the market.
    #[must_use]
    pub fn found(
        seed: u64,
        (wealth, continent): (Wealth, Continent),
        name: Option<(String, ClubName)>,
        data: &DesignData,
    ) -> Self {
        let rng = ChaCha8Rng::seed_from_u64(seed);
        let mut state = Self::opened(rng, Vec::new(), (wealth, continent), name, data);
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

    /// Signs starter `a` as the club's first fighter, on its asked terms, as `start`'s
    /// fighter is; the other starters stay free agents. Nothing if `a` is not a starter.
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
        fighters: Vec<CareerFighter>,
        (wealth, continent): (Wealth, Continent),
        name: Option<(String, ClubName)>,
        data: &DesignData,
    ) -> Self {
        let (culture, name) = name.unwrap_or_default();
        let mut state = Self {
            name,
            culture,
            week: 1,
            money: i64::from(data.economy.wealth.get(wealth).starting_money),
            wealth,
            continent,
            fighters,
            colosseums: Vec::new(),
            rivals: Vec::new(),
            free_agents: Vec::new(),
            transfer_list: Vec::new(),
            kept: Vec::new(),
            sale_offers: Vec::new(),
            counter_offer: None,
            staff: Staff::default(),
            staff_market: Vec::new(),
            ludus: Ludus::default(),
            news: Vec::new(),
            relations: BTreeMap::new(),
            journal: Journal::default(),
            last_fighter_id: 0,
            starters: Vec::new(),
            rng,
        };
        state.open_world(data);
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
    /// for each post. Last, names the fighters in activity who have none, and the
    /// player's club if it has none (`name_the_club`), and gives a contract to the
    /// club's fighters in activity who have none: the first one, those of an older save.
    /// First of all, the club's ludus gets its starting plot if it has no plan of the rules' size.
    pub fn open_world(&mut self, data: &DesignData) {
        let plots = data.ludus.plot_count();
        if self.ludus.owned.len() != plots {
            self.ludus = Ludus::new(&data.ludus);
        }
        for rival in self
            .rivals
            .iter_mut()
            .filter(|r| r.ludus.owned.len() != plots)
        {
            rival.ludus = Ludus::new(&data.ludus);
        }
        let drawn = self.rivals.len();
        let count = usize::try_from(data.world.clubs.count).unwrap_or(0);
        while self.rivals.len() < count {
            let club = rivals::random_club(&mut self.rng, (&self.rivals, &self.name), data);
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
                let fighter = self.named(fighter, Some(self.rivals[club].continent), data);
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
        self.name_the_nameless(data);
        self.name_the_club(data);
        self.place_the_unplaced(data);
        for i in 0..self.fighters.len() {
            let fighter = &self.fighters[i];
            if fighter.status == Status::Active && fighter.contract.is_none() {
                self.fighters[i].contract = Some(self.contract_for(fighter, data));
            }
        }
    }

    /// Names the player's club if it has no name: a culture of its continent, then a
    /// name of it that no open rival club bears.
    fn name_the_club(&mut self, data: &DesignData) {
        if !self.name.name.is_empty() {
            return;
        }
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
            let fighter = self.named(fighter, Some(self.rivals[club].continent), data);
            self.rivals[club].fighters.push(fighter);
        }
    }

    /// `fighter` named as it comes into the world: the next `id`, a culture drawn on
    /// `continent` (on any without one, `rivals::culture_on`), then one of its
    /// fighters' names that no fighter in activity bears (`names::fighter_name`); it is
    /// on `continent`, or else its culture's.
    pub(super) fn named(
        &mut self,
        mut fighter: CareerFighter,
        continent: Option<Continent>,
        data: &DesignData,
    ) -> CareerFighter {
        self.last_fighter_id += 1;
        fighter.id = self.last_fighter_id;
        fighter.location = continent;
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

    /// Names the fighters in activity who have none: the club's first, and all those
    /// of a game saved before fighters had names. The club's are of its continent, a
    /// rival club's of its own, the free agents of any.
    fn name_the_nameless(&mut self, data: &DesignData) {
        let nameless = |f: &CareerFighter| {
            f.status == Status::Active && f.moved_to.is_none() && f.name.is_empty()
        };
        for i in 0..self.fighters.len() {
            if nameless(&self.fighters[i]) {
                let fighter = self.fighters[i].clone();
                self.fighters[i] = self.named(fighter, Some(self.continent), data);
            }
        }
        for club in 0..self.rivals.len() {
            let home = self.rivals[club].continent;
            for i in 0..self.rivals[club].fighters.len() {
                if nameless(&self.rivals[club].fighters[i]) {
                    let fighter = self.rivals[club].fighters[i].clone();
                    self.rivals[club].fighters[i] = self.named(fighter, Some(home), data);
                }
            }
        }
        for a in 0..self.free_agents.len() {
            if nameless(&self.free_agents[a]) {
                let fighter = self.free_agents[a].clone();
                self.free_agents[a] = self.named(fighter, None, data);
            }
        }
    }

    /// Puts the fighters in activity of a game saved before they had a place where they
    /// would have come into the world: at their club's home, a free agent on its
    /// culture's continent.
    fn place_the_unplaced(&mut self, data: &DesignData) {
        let unplaced = |f: &CareerFighter| f.location.is_none() && f.moved_to.is_none();
        for f in self.fighters.iter_mut().filter(|f| unplaced(f)) {
            f.location = Some(self.continent);
        }
        for rival in &mut self.rivals {
            for f in rival.fighters.iter_mut().filter(|f| unplaced(f)) {
                f.location = Some(rival.continent);
            }
        }
        for f in self.free_agents.iter_mut().filter(|f| unplaced(f)) {
            f.location = data.culture(&f.culture).map(|c| c.continent);
        }
    }
}
