//! The off-season: rookies, ageing, wealth, clubs closing and founded, recruiting.

use super::*;

#[test]
fn rookies_arrive_and_old_fighters_worth_less_are_released_in_the_off_season() {
    let mut data = data();
    // Nobody retires, so that the release alone decides.
    data.fighter.retirement.per_year = 0;
    data.fighter.retirement.per_permanent_injury = 0;
    let market = &data.economy.market;
    let mut state = game(3, &data);
    state.fighters[0].status = Status::Retired;
    let calendar = &data.calendar;
    let off_season = u64::from(calendar.competition_weeks + calendar.great_event_weeks + 1);
    while state.week < off_season {
        next_week(&mut state, &Decisions::default(), &data);
    }
    // Two old fighters of the cautious club: the best stays, the worst goes.
    let roster = &mut state.rivals[0].fighters;
    let active: Vec<usize> = (0..roster.len())
        .filter(|&j| roster[j].status == Status::Active)
        .collect();
    let worth = |f: &CareerFighter| value(f, market);
    let best = *active.iter().max_by_key(|&&j| worth(&roster[j])).unwrap();
    let worst = *active.iter().min_by_key(|&&j| worth(&roster[j])).unwrap();
    // Too tired to fight that week, so that neither dies before the off-season.
    for j in [best, worst] {
        roster[j].age = market.release_age;
        roster[j].form = crate::fighter::form::Form::new(10);
    }
    next_week(&mut state, &Decisions::default(), &data);
    let status = |j: usize| state.rivals[0].fighters[j].status;
    assert_ne!(status(best), Status::Released);
    assert_eq!(status(worst), Status::Released);
    let rookies = state
        .free_agents
        .iter()
        .chain(state.rivals.iter().flat_map(|r| &r.fighters))
        .filter(|f| f.age == market.rookie_age && f.status == Status::Active)
        .count();
    assert!(rookies >= 8, "{rookies} rookies");
    assert!(state.available_free_agents() <= usize::try_from(market.max_free_agents).unwrap());
}

#[test]
fn everyone_ages_at_the_start_of_the_off_season_whenever_they_arrived() {
    let data = data();
    let mut state = game(1, &data);
    let calendar = &data.calendar;
    let off_season = u64::from(calendar.competition_weeks + calendar.great_event_weeks + 1);
    while state.week < off_season / 2 {
        next_week(&mut state, &Decisions::default(), &data);
    }
    // A free agent arrived mid-season, a year away from its birthday by its own count.
    let agent = crate::market::free_agent(&mut state.rng, &data);
    state.free_agents.push(agent.clone());
    while state.week < off_season {
        let summary = next_week(&mut state, &Decisions::default(), &data);
        assert!(summary.reports.iter().flatten().all(|r| !r.birthday));
    }
    let before = state.clone();
    let summary = next_week(&mut state, &Decisions::default(), &data);
    let fighters = before.fighters.iter().zip(&state.fighters);
    for ((was, is), report) in fighters.zip(&summary.reports) {
        if was.status == Status::Active && is.status != Status::Dead {
            assert_eq!(is.age, was.age + 1);
            assert!(report.as_ref().is_some_and(|r| r.birthday));
        }
    }
    // Signed or not, it lives on with its potential and its look.
    let now = state
        .free_agents
        .iter()
        .chain(state.rivals.iter().flat_map(|r| &r.fighters));
    let same: Vec<_> = now
        .filter(|f| {
            // But for its tunic, of the club it joined.
            let (mut now, mut then) = (f.appearance.clone(), agent.appearance.clone());
            now.wear(UNDYED);
            then.wear(UNDYED);
            f.potential == agent.potential && now == then
        })
        .collect();
    assert_eq!(same.len(), 1);
    assert_eq!(same[0].age, agent.age + 1);
}

/// The week of `state` that starts the off-season, played next.
fn up_to_the_off_season(state: &mut GameState, data: &DesignData) {
    let calendar = &data.calendar;
    let off_season = u64::from(calendar.competition_weeks + calendar.great_event_weeks + 1);
    while state.week < off_season {
        next_week(state, &Decisions::default(), data);
    }
}

#[test]
fn wealth_follows_money_at_the_off_season_with_no_patron() {
    let data = data();
    let rules = &data.economy.wealth;
    let mut state = game_of(7, Wealth::Poor, &data);
    assert_eq!(state.money, i64::from(rules.poor.starting_money));
    state.fighters[0].status = Status::Retired;
    let summary = next_week(&mut state, &Decisions::default(), &data);
    // Without fighters, no money comes in.
    assert_eq!(flows(&summary), []);
    assert_eq!(summary.wealth, None);
    up_to_the_off_season(&mut state, &data);
    // Rich enough to rise, while the rich rival club is ruined.
    state.money = i64::from(rules.modest.from) + 1000;
    state.rivals[0].money = 0;
    let summary = next_week(&mut state, &Decisions::default(), &data);
    assert_eq!(summary.wealth, Some(Wealth::Modest));
    assert_eq!(state.wealth, Wealth::Modest);
    assert_eq!(state.rivals[0].wealth, Wealth::Modest);
    let summary = next_week(&mut state, &Decisions::default(), &data);
    assert_eq!(flows(&summary), []);
    assert_eq!(summary.wealth, None);
}

#[test]
fn a_club_ruined_two_off_seasons_closes_and_a_new_one_is_founded() {
    let mut data = data();
    data.world.clubs.founded = 1;
    data.world.clubs.ruined_seasons = 2;
    let mut state = game(7, &data);
    let poor = 1;
    // Ruined at the last off-season already.
    state.rivals[poor].ruined_seasons = 1;
    up_to_the_off_season(&mut state, &data);
    state.rivals[poor].money = 0;
    // A rich club without money is not ruined: it becomes modest first.
    state.rivals[0].money = 0;
    let leaving = state.rivals[poor].active();
    let week = state.week;
    next_week(&mut state, &Decisions::default(), &data);
    let closed = &state.rivals[poor];
    assert_eq!(closed.closed, Some(week));
    assert_eq!(closed.active(), 0);
    // Released, unless it retired at its birthday or died in a fight the same week.
    let released = closed
        .fighters
        .iter()
        .filter(|f| matches!(f.status, Status::Released | Status::Retired | Status::Dead));
    assert!(released.count() >= leaving);
    assert_eq!(closed.staff, Staff::default());
    assert!(state.rivals[0].is_open());
    let founded = &state.rivals[3];
    assert!(founded.is_open());
    // A rich one may buy one more the same week.
    assert!(founded.active() >= usize::try_from(data.world.roster.wanted).unwrap());
    let told: Vec<_> = state.news.iter().map(|n| (n.week, n.what)).collect();
    assert!(told.contains(&(week, WorldNews::Closed(poor))));
    assert!(told.contains(&(week, WorldNews::Founded(3))));
    // Closed, it hires no one, signs no one and is offered no fighter.
    state.rivals[poor].money = 100_000;
    next_week(&mut state, &Decisions::default(), &data);
    assert_eq!(state.rivals[poor].active(), 0);
    assert_eq!(state.rivals[poor].staff, Staff::default());
    assert!(!state.rival_has_place(poor, &data));
    // The news fade after `news_weeks`.
    let kept = u64::from(data.world.news_weeks);
    while state.week <= week + kept {
        next_week(&mut state, &Decisions::default(), &data);
    }
    assert!(state.news.iter().all(|n| n.week > week));
}

#[test]
fn a_poor_club_signs_the_free_agent_of_the_best_potential_its_recruiter_sees() {
    let data = data();
    let mut state = game(7, &data);
    let (poor, modest) = (1, 2);
    assert_eq!(state.rivals[poor].wealth, Wealth::Poor);
    assert_eq!(state.rivals[modest].wealth, Wealth::Modest);
    // A weak free agent of great potential, among the others.
    let gem = (0..state.free_agents.len())
        .find(|&a| state.free_agents[a].status == Status::Active)
        .unwrap();
    state.free_agents[gem].stats = state.free_agents[gem].stats.map(|_| 1);
    state.free_agents[gem].potential = state.free_agents[gem].potential.map(|_| 500);
    let potential = state.free_agents[gem].potential;
    // The modest club, one fighter short, wants what a fighter shows: not the gem.
    state.rivals[modest].fighters[0].status = Status::Dead;
    let mut first = state.clone();
    rival_signings(&mut first, &data);
    assert_ne!(
        first.rivals[modest].fighters.last().unwrap().potential,
        potential
    );
    // Without a recruiter able to tell, the poor club does the same.
    state.rivals[poor].fighters[0].status = Status::Dead;
    let mut blind = state.clone();
    rival_signings(&mut blind, &data);
    assert_ne!(
        blind.rivals[poor].fighters.last().unwrap().potential,
        potential
    );
    // With one, it signs the gem.
    let recruiter = Staff::of_levels(&[(Role::Recruiter, 5)], &data.economy.staff);
    state.rivals[poor].staff = recruiter;
    rival_signings(&mut state, &data);
    assert_eq!(
        state.rivals[poor].fighters.last().unwrap().potential,
        potential
    );
    assert_eq!(state.free_agents[gem].status, Status::Sold);
}

#[test]
fn a_fighter_let_go_comes_back_only_once_its_grudge_fades() {
    let data = data();
    let mut state = game(7, &data);
    let modest = 2;
    // The best free agent there is, once the modest club's own.
    star(&mut state.rivals[modest].fighters[0]);
    let id = state.rivals[modest].fighters[0].id;
    let club = RivalId {
        club: modest,
        fighter: 0,
    };
    release_rival(&mut state, club, &data);
    let agent = state.free_agents.len() - 1;
    let ties = &data.world.ties;
    assert_eq!(
        state.free_agents[agent].tie(Club::Rival(modest)),
        ties.released
    );
    let mut soon = state.clone();
    rival_signings(&mut soon, &data);
    assert_ne!(soon.rivals[modest].fighters.last().unwrap().id, id);
    assert_eq!(soon.free_agents[agent].status, Status::Active);
    // Weeks later, the grudge has faded: the club takes it back.
    while state.free_agents[agent].tie(Club::Rival(modest)) < ties.refuses_below {
        state.free_agents[agent].tie_week(None, ties);
    }
    rival_signings(&mut state, &data);
    assert_eq!(state.rivals[modest].fighters.last().unwrap().id, id);
}

/// Makes `fighter` the one every club wants, and one who never refuses a famous club.
fn star(fighter: &mut CareerFighter) {
    fighter.stats = fighter.stats.map(|_| 500);
    fighter.fame = Fame::default();
    fighter.personality.ego = crate::fighter::personality::TraitValue::new(0);
}

#[test]
fn a_rich_club_buys_better_fighters_from_poorer_clubs_and_lets_its_weakest_go() {
    let data = data();
    let max = usize::try_from(data.world.roster.max).unwrap();
    let mut state = game(7, &data);
    let (rich, poor, modest) = (0, 1, 2);
    assert_eq!(state.rivals[rich].wealth, Wealth::Rich);
    state.rivals[rich].money = 100_000;
    // Full, and famous enough that no one refuses it.
    state.rivals[rich].fighters[1].fame = Fame::default().changed_by(40);
    while state.rivals[rich].active() < max {
        let fighter = state.rivals[rich].fighters[1].clone();
        state.rivals[rich].fighters.push(fighter);
    }
    let (_, weakest_one) = weakest(&state, rich, &data).unwrap();
    star(&mut state.rivals[poor].fighters[0]);
    let id = RivalId {
        club: poor,
        fighter: 0,
    };
    state.colosseums[0].champion = Some(Contender::Rival(id));
    let asked = state.asking_price(id, &data).unwrap();
    let price = i64::from(asked);
    rich_purchases(&mut state, &data);
    let bought_champion = WorldNews::ChampionBought {
        colosseum: 0,
        fighter: id,
        buyer: rich,
        price: asked,
    };
    let told: Vec<_> = state.news.iter().map(|n| n.what).collect();
    assert_eq!(told, [bought_champion]);
    assert_eq!(state.rival_fighter(id).unwrap().status, Status::Sold);
    let bought = state.rivals[rich].fighters.last().unwrap();
    assert!(bought.stats.to_array().iter().all(|&s| s == 500));
    let to = RivalId {
        club: rich,
        fighter: state.rivals[rich].fighters.len() - 1,
    };
    let left = state.rival_fighter(id).unwrap();
    assert_eq!(left.moved_to, Some(Contender::Rival(to)));
    assert_eq!(state.rivals[rich].money, 100_000 - price);
    let released = &state.rivals[rich].fighters[weakest_one];
    assert_eq!(released.status, Status::Released);
    assert_eq!(state.rivals[rich].active(), max);
    // The modest club, with money and fame, never buys the star from the rich one.
    let star_value = value(bought, &data.economy.market);
    state.rivals[modest].money = 100_000;
    state.rivals[modest].fighters[1].fame = Fame::default().changed_by(40);
    let mut modest_try = state.clone();
    assert_eq!(
        buy_from_rival(&mut modest_try, modest, star_value, &data),
        None
    );
    // Rich too, it may, once the star has played half a season for its new club.
    state.rivals[modest].wealth = Wealth::Rich;
    let mut too_soon = state.clone();
    assert_eq!(
        buy_from_rival(&mut too_soon, modest, star_value, &data),
        None
    );
    let bought = state.rivals[rich].fighters.last().unwrap();
    state.week = GameState::sellable_from(bought, &data);
    assert_eq!(state.week, 1 + u64::from(data.calendar.season_weeks() / 2));
    assert_eq!(
        buy_from_rival(&mut state, modest, star_value, &data),
        Some(rich)
    );
}

#[test]
fn a_fighter_who_joined_the_club_is_sold_only_after_half_a_season() {
    let data = data();
    let mut state = game(7, &data);
    let signing = sign(&state, 0, &data);
    market_moves(&mut state, &[signing], &data, &mut Vec::new());
    let signed = state.fighters.len() - 1;
    assert_eq!(state.fighters[signed].joined, Some(1));
    // The fighter there from the start may be listed, not the one just signed.
    assert!(state.may_move(Move::List(0), &data));
    assert!(!state.may_move(Move::List(signed), &data));
    state.week = GameState::sellable_from(&state.fighters[signed], &data);
    assert!(state.may_move(Move::List(signed), &data));
}

#[test]
fn at_the_off_season_a_rich_club_lets_go_at_any_age_whoever_no_longer_performs() {
    let data = data();
    let mut state = game(3, &data);
    state.fighters[0].status = Status::Retired;
    let (rich, poor) = (0, 1);
    up_to_the_off_season(&mut state, &data);
    state.rivals[rich].money = 100_000;
    state.rivals[poor].money = 0;
    // A young fighter worth little in each club, too tired to fight that week.
    let mut weak = Vec::new();
    for club in [rich, poor] {
        let roster = &mut state.rivals[club].fighters;
        let j = (0..roster.len())
            .find(|&j| roster[j].status == Status::Active)
            .unwrap();
        roster[j].stats = roster[j].stats.map(|_| 1);
        roster[j].form = crate::fighter::form::Form::new(10);
        roster[j].age = 22;
        weak.push(j);
    }
    next_week(&mut state, &Decisions::default(), &data);
    assert_eq!(state.rivals[rich].wealth, Wealth::Rich);
    assert_eq!(
        state.rivals[rich].fighters[weak[0]].status,
        Status::Released
    );
    // The poor club keeps its young: they are what it bets on.
    assert_eq!(state.rivals[poor].wealth, Wealth::Poor);
    assert_ne!(
        state.rivals[poor].fighters[weak[1]].status,
        Status::Released
    );
}

#[test]
fn a_rival_club_buys_from_another_when_no_free_agent_suits_it() {
    let data = data();
    let market = &data.economy.market;
    let mut state = game(7, &data);
    // Only weak free agents, and the cautious club rich and one fighter short.
    for agent in &mut state.free_agents {
        agent.stats = agent.stats.map(|_| 1);
    }
    state.rivals[0].money = 100_000;
    state.rivals[0].fighters[0].status = Status::Dead;
    let mut bought = None;
    for _ in 0..20 {
        let before = state.clone();
        rival_signings(&mut state, &data);
        let newcomer = Contender::Rival(RivalId {
            club: 0,
            fighter: state.rivals[0].fighters.len() - 1,
        });
        let from = (1..state.rivals.len())
            .flat_map(|club| {
                let fighters = &state.rivals[club].fighters;
                (0..fighters.len()).map(move |fighter| RivalId { club, fighter })
            })
            .find(|&id| {
                let f = state.rival_fighter(id).unwrap();
                f.status == Status::Sold && f.moved_to == Some(newcomer)
            });
        if let Some(id) = from {
            bought = Some((before, id));
            break;
        }
        // The fighter refused: again, with other draws.
        state = before;
        state.rng = ChaCha8Rng::seed_from_u64(state.rng.random());
    }
    let (before, id) = bought.expect("a purchase in 20 tries");
    let price = before.asking_price(id, &data).unwrap();
    let fighter = before.rival_fighter(id).unwrap();
    // The most valuable of the other clubs, paid at its club's price.
    let best = (1..before.rivals.len())
        .flat_map(|club| before.rivals[club].fighters.iter())
        .filter(|f| f.status == Status::Active)
        .map(|f| value(f, market))
        .max()
        .unwrap();
    assert_eq!(value(fighter, market), best);
    assert_eq!(state.rivals[0].money, 100_000 - i64::from(price));
    assert_eq!(state.rivals[0].active(), 10);
    // The seller fills its place again, from the free agents: it does not buy back.
    assert_eq!(state.rivals[id.club].active(), 10);
    assert_eq!(
        state.rivals[id.club].money,
        before.rivals[id.club].money + i64::from(price)
    );
    // A club that cannot pay signs the free agent anyway.
    let mut poor = game(7, &data);
    for agent in &mut poor.free_agents {
        agent.stats = agent.stats.map(|_| 1);
    }
    poor.rivals[0].money = 0;
    poor.rivals[0].fighters[0].status = Status::Dead;
    let agents = poor.available_free_agents();
    rival_signings(&mut poor, &data);
    assert_eq!(poor.available_free_agents(), agents - 1);
    assert_eq!(poor.rivals[0].active(), 10);
}
