//! A new game, the world it opens and the first weeks.

use super::*;

#[test]
fn the_season_opens_with_a_melee_in_every_colosseum_even_without_the_club() {
    let data = data();
    let mut state = game(3, &data);
    assert!(state.opens_season(&data));
    let before = state.clone();
    let summary = next_week(&mut state, &plan(Activity::Rest, false), &data);
    let outsiders = |s: &GameState| -> u32 {
        let rivals = s.rivals.iter().flat_map(|r| &r.fighters);
        let records = rivals.chain(&s.free_agents).map(|f| f.record);
        records.map(|r| r.wins + r.losses + r.draws).sum()
    };
    // Many fought in the melees, each a fight of their record.
    assert!(outsiders(&state) >= outsiders(&before) + 2 * 3);
    // Arles' melees take everyone who would fight; Rome's, with no one left to
    // fill it, is called off.
    for (c, colosseum) in state.colosseums.iter().enumerate().take(1) {
        let moved = colosseum
            .ranking
            .iter()
            .filter(|r| before.colosseums[c].elo(r.contender, &data.world) != r.elo)
            .count();
        assert!(moved >= 3, "colosseum {c}: {moved}");
    }
    assert!(summary.reports[0].as_ref().unwrap().fight.is_none());
    // Past the first week, no melee until next season.
    assert!(!state.opens_season(&data));
    let summary = next_week(
        &mut state,
        &plan(Activity::Melee(ColosseumId(0)), false),
        &data,
    );
    let report = summary.reports[0].as_ref().unwrap();
    assert_eq!(report.plan.activity, Activity::Rest);
    state.week = u64::from(data.calendar.season_weeks()) + 1;
    assert!(state.opens_season(&data));
}

#[test]
fn a_colosseum_with_more_entrants_than_a_melee_holds_plays_several() {
    let mut data = data();
    data.combat.melee.max_fighters = 4;
    let mut state = game(3, &data);
    let plans = state.outsider_plans(&data);
    let arles = Activity::Melee(ColosseumId(0));
    let entered: Vec<Contender> = super::outsiders::outsiders(&state.rivals, &state.free_agents)
        .filter(|&o| plans.of(o).is_some_and(|p| p.activity == arles))
        .collect();
    assert!(entered.len() > 4);
    let before = state.clone();
    next_week(&mut state, &plan(Activity::Rest, false), &data);
    // Each one fought once, but those sold since, whose entry keeps its old record.
    for o in entered {
        let fights = |s: &GameState| {
            let f = super::outsiders::outsider(&s.rivals, &s.free_agents, o).unwrap();
            (f.status, f.record.wins + f.record.losses + f.record.draws)
        };
        let (status, after) = fights(&state);
        if status != Status::Sold {
            assert_eq!(after, fights(&before).1 + 1, "{o:?}");
        }
    }
}

#[test]
fn the_club_s_fighters_share_a_melee_and_pay_and_earn_for_it() {
    let data = data();
    let mut state = game(2, &data);
    let mut rng = ChaCha8Rng::seed_from_u64(11);
    state.fighters.push(CareerFighter::random(&mut rng, &data));
    let arles = Activity::Melee(ColosseumId(0));
    let entered = WeekPlan {
        activity: arles,
        care: false,
        refused: Refused::NONE,
        loadout: 0,
        focus: None,
    };
    let decisions = Decisions {
        plans: vec![entered; 2],
        ..Decisions::default()
    };
    let summary = next_week(&mut state, &decisions, &data);
    let fights: Vec<&crate::fighter::career::FightSummary> = summary
        .reports
        .iter()
        .map(|r| r.as_ref().unwrap().fight.as_ref().unwrap())
        .collect();
    // One melee, seen by each from its own place.
    assert_eq!(fights[0].seed, fights[1].seed);
    assert_ne!(fights[0].me, fights[1].me);
    assert!(fights[0].is_melee());
    // The journal keeps the week, and its melee plays again from a reloaded save.
    let reloaded = crate::save::from_json(&crate::save::to_json(&state), &data).unwrap();
    let last = reloaded.journal.last.as_ref().unwrap();
    assert_eq!((last.week, &last.summary), (1, &summary));
    let mut replay = fights[0].start(&data);
    let mut ais = crate::duel::ais(&replay);
    let ticks = replay.max_ticks;
    crate::combat::run(&mut replay, &mut ais, ticks);
    assert_eq!(crate::log::Report::new(&replay), fights[0].report);
    let entries: Vec<usize> = reloaded.journal.fighters.iter().map(Vec::len).collect();
    assert_eq!(entries, [1, 1]);
    let size = fights[0].setup.fighters.len();
    assert!((3..=20).contains(&size));
    let purses = &data.world.colosseums[0].purses;
    for (i, fight) in fights.iter().enumerate() {
        let money: Vec<(Flow, i64)> = summary
            .ledger
            .iter()
            .filter(|t| t.fighter == Some(i))
            .map(|t| (t.flow, t.amount))
            .collect();
        // Its place's share, whoever it is.
        let paid = (size, data.combat.melee.paid_places);
        let share = i64::from(purses.melee_receipts(fight.place, paid));
        assert_eq!(
            money.contains(&(Flow::Receipts, share)),
            share != 0,
            "{money:?}"
        );
        assert!(!money.iter().any(|&(flow, _)| flow == Flow::WinPrize));
        assert!(money.contains(&(Flow::Upkeep, -i64::from(data.economy.upkeep))));
        // Ranked in Arles from its place, which may leave its Elo where it started,
        // unless it died there.
        let ranking = &state.colosseums[0].ranking;
        let ranked = ranking.iter().any(|r| r.contender == Contender::Club(i));
        assert_eq!(ranked, !fight.died);
    }
}

#[test]
fn a_new_game_starts_at_week_one_with_the_seed_s_fighter() {
    let data = data();
    let state = game(7, &data);
    assert_eq!(state.week, 1);
    assert_eq!(state.date(&data), Date { season: 1, week: 1 });
    let wealth = &data.economy.wealth;
    assert_eq!(state.wealth, Wealth::Modest);
    assert_eq!(state.money, i64::from(wealth.modest.starting_money));
    // Named as it comes into the world, by a culture of the club's continent.
    let mut fighter = CareerFighter::random(&mut ChaCha8Rng::seed_from_u64(7), &data);
    let named = &state.fighters[0];
    let culture = data.culture(&named.culture).unwrap();
    assert_eq!(culture.continent, state.continent);
    assert!(culture.fighters.contains(&named.name.name), "{named:?}");
    fighter.id = named.id;
    fighter.name.clone_from(&named.name);
    fighter.culture.clone_from(&named.culture);
    fighter.location = Some(state.continent);
    // Under contract until the third season's off-season.
    fighter.contract = Some(state.contract_for(&fighter, &data));
    assert_eq!(named.contract.map(|c| c.ends), Some(3));
    assert_eq!(state.fighters, [fighter]);
    // A rich club starts with more money, and the same fighter.
    let rich = game_of(7, Wealth::Rich, &data);
    assert_eq!(rich.money, i64::from(wealth.rich.starting_money));
    assert_eq!(rich.fighters, state.fighters);
    // The rival clubs start with their wealth's money.
    let state = GameState::new(7, &data);
    for rival in &state.rivals {
        assert_eq!(
            rival.money,
            i64::from(wealth.get(rival.wealth).starting_money)
        );
    }
}

#[test]
fn the_rival_clubs_open_with_the_colosseums_fighters() {
    let data = data();
    let state = game(7, &data);
    // Fifteen in each colosseum, shared out in turn: ten for each club.
    assert!(state.rivals.iter().all(|r| r.fighters.len() == 10));
    for colosseum in &state.colosseums {
        assert_eq!(colosseum.ranking.len(), 15);
        assert!(matches!(colosseum.champion, Some(Contender::Rival(_))));
    }
    let first = |c: usize| match state.colosseums[c].ranking[0].contender {
        Contender::Rival(id) => state.rival_fighter(id).unwrap().clone(),
        Contender::Club(_) | Contender::FreeAgent(_) => unreachable!(),
    };
    let total = |f: &CareerFighter| f.stats.to_array().iter().sum::<u32>();
    // Rome's are stronger.
    assert!(total(&first(1)) > total(&first(0)));
    assert_eq!(
        state.free_agents.len(),
        usize::try_from(data.economy.market.min_free_agents).unwrap()
    );
}

#[test]
fn the_club_bears_a_name_of_its_culture_or_the_one_chosen_and_no_rival_takes_it() {
    let data = DesignData::load().unwrap();
    let start = |name| GameState::start(7, (Wealth::Modest, Continent::Asia), name, &data);
    let drawn = start(None);
    let culture = data.culture(&drawn.culture).unwrap();
    assert_eq!(culture.continent, Continent::Asia);
    assert!(culture.names.contains(&drawn.name.name), "{:?}", drawn.name);
    assert!(
        culture.clubs.contains(&drawn.name.pattern),
        "{:?}",
        drawn.name
    );
    assert!(drawn.rivals.iter().all(|r| r.name != drawn.name));
    // The name a rival club would have drawn, chosen by the player, is the club's.
    let wanted = (
        drawn.rivals[0].culture.clone(),
        drawn.rivals[0].name.clone(),
    );
    let chosen = start(Some(wanted.clone()));
    assert_eq!((chosen.culture.clone(), chosen.name.clone()), wanted);
    assert!(chosen.rivals.iter().all(|r| r.name != chosen.name));
    // A game saved before the club had a name gets one when loaded.
    let mut old = drawn.clone();
    old.name = ClubName::default();
    old.culture.clear();
    old.open_world(&data);
    let culture = data.culture(&old.culture).unwrap();
    assert_eq!(culture.continent, Continent::Asia);
    assert!(culture.names.contains(&old.name.name), "{:?}", old.name);
}

#[test]
fn the_world_opens_with_clubs_drawn_from_every_culture() {
    let data = DesignData::load().unwrap();
    let state = GameState::new(7, &data);
    let clubs = &data.world.clubs;
    assert_eq!(state.rivals.len(), usize::try_from(clubs.count).unwrap());
    let wanted = usize::try_from(data.world.roster.wanted).unwrap();
    let mut names = Vec::new();
    let mut cultures = Vec::new();
    for rival in &state.rivals {
        // Named by its culture, unlike any other, with a full roster.
        let culture = data.culture(&rival.culture).unwrap();
        assert!(culture.names.contains(&rival.name.name), "{:?}", rival.name);
        assert!(
            culture.clubs.contains(&rival.name.pattern),
            "{:?}",
            rival.name
        );
        assert!(rival.active() >= wanted);
        assert_eq!(
            rival.money,
            i64::from(data.economy.wealth.get(rival.wealth).starting_money)
        );
        names.push(&rival.name);
        cultures.push(rival.culture.as_str());
    }
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), state.rivals.len());
    cultures.sort_unstable();
    cultures.dedup();
    assert!(cultures.len() > 5, "{cultures:?}");
    // Many poor clubs, few rich ones.
    let count = |wealth| state.rivals.iter().filter(|r| r.wealth == wealth).count();
    assert!(count(Wealth::Poor) > count(Wealth::Rich));
    assert!(count(Wealth::Rich) > 0);
    // Each continent has its share of the clubs, each club a culture of its own
    // continent and the residents of its continent's colosseums.
    for continent in Continent::ALL {
        let home: Vec<usize> = (0..state.rivals.len())
            .filter(|&k| state.rivals[k].continent == continent)
            .collect();
        assert_eq!(home.len(), 8, "{continent:?}");
        for &k in &home {
            let culture = data.culture(&state.rivals[k].culture).unwrap();
            assert_eq!(culture.continent, continent);
            // Its fighters are of its continent too.
            for f in &state.rivals[k].fighters {
                let culture = data.culture(&f.culture).unwrap();
                assert_eq!(culture.continent, continent);
                assert!(culture.fighters.contains(&f.name.name), "{:?}", f.name);
            }
        }
        for id in data.world.colosseums_of(continent) {
            let colosseum = &state.colosseums[usize::try_from(id.0).unwrap()];
            assert!(colosseum.ranking.iter().all(|r| match r.contender {
                Contender::Rival(id) => home.contains(&id.club),
                _ => false,
            }));
        }
    }
    // The same seed draws the same world.
    assert_eq!(GameState::new(7, &data).rivals, state.rivals);
}

#[test]
fn a_founded_club_picks_its_first_fighter_and_the_others_stay_free_agents() {
    let data = DesignData::load().unwrap();
    let mut state = GameState::found(7, (Wealth::Modest, Continent::Asia), None, &data);
    assert_eq!(state.fighters.len(), 0);
    let classes: Vec<_> = state
        .starters
        .iter()
        .map(|&a| state.free_agents[a].class.0)
        .collect();
    assert_eq!(
        classes,
        (0..).take(data.classes.len()).collect::<Vec<u32>>()
    );
    let (picked, others) = (state.starters[1], state.starters.clone());
    let id = state.free_agents[picked].id;
    state.pick_starter(picked, &data);
    assert_eq!(state.starters, Vec::<usize>::new());
    assert_eq!(state.fighters.len(), 1);
    assert_eq!(state.fighters[0].id, id);
    assert!(state.fighters[0].contract.is_some());
    for &a in &others {
        let active = state.free_agents[a].status == Status::Active;
        assert_eq!(active, a != picked);
    }
    // Once one is picked, no other can be.
    state.pick_starter(others[0], &data);
    assert_eq!(state.fighters.len(), 1);
}

#[test]
fn a_fighter_travels_a_week_to_fight_abroad_and_pays_the_journey() {
    let data = DesignData::load().unwrap();
    let world = &data.world;
    let state = GameState::start(7, (Wealth::Modest, Continent::Asia), None, &data);
    // The suggestion sends it to the free colosseum of its continent.
    let samarkand = world.first_colosseum(Continent::Asia);
    let home = world.colosseum(samarkand).unwrap();
    assert_eq!(
        (home.continent, home.purses.entry_fee),
        (Continent::Asia, 0)
    );
    let fit = (1..=2)
        .map(|week| GameState {
            week,
            ..state.clone()
        })
        .map(|s| s.suggested_plan(0, &data).activity)
        .find(|&a| a != Activity::Train);
    assert!(matches!(fit, Some(Activity::Fight(id) | Activity::Melee(id)) if id == samarkand));
    // Arles, in Europe, at its fee alone: first a week on the way, the journey paid,
    // and it arrives tired.
    let arles = ColosseumId(0);
    assert_eq!(state.entry_fee(arles, &data), Some(0));
    let mut state = state;
    assert_eq!(state.fighters[0].location, Some(Continent::Asia));
    let to_arles = plan(Activity::Fight(arles), false);
    let form = state.fighters[0].form.value();
    let summary = next_week(&mut state, &to_arles, &data);
    let travel = data.fighter.form.travel;
    assert_eq!(state.fighters[0].form.value(), form.saturating_sub(travel));
    let week = summary.reports[0].as_ref().unwrap();
    assert_eq!(week.plan.activity, Activity::Travel(Continent::Europe));
    assert!(week.fight.is_none());
    assert!(flows(&summary).contains(&(Flow::Travel, -i64::from(world.travel_fee))));
    assert_eq!(state.fighters[0].location, Some(Continent::Europe));
    // There, it fights in Arles, but neither trains nor is cared for, far from its
    // ludus.
    let summary = next_week(&mut state, &to_arles, &data);
    let week = summary.reports[0].as_ref().unwrap();
    assert_eq!(week.plan.activity, Activity::Fight(arles));
    assert!(week.fight.is_some());
    let summary = next_week(&mut state, &plan(Activity::Train, true), &data);
    let week = summary.reports[0].as_ref().unwrap().plan;
    assert_eq!((week.activity, week.care), (Activity::Rest, false));
    // Back home, a week again.
    let home = located(
        WeekPlan {
            activity: Activity::Fight(samarkand),
            ..week
        },
        &state.fighters[0],
        Continent::Asia,
        &data,
    );
    assert_eq!(home.activity, Activity::Travel(Continent::Asia));
    // The rival clubs plan their fights where their fighters are, and seldom travel.
    let plans = state.rival_plans(&data);
    let mut home_fights = 0;
    let mut abroad = 0;
    for (rival, plans) in state.rivals.iter().zip(&plans) {
        for (fighter, plan) in rival.fighters.iter().zip(plans) {
            match plan.activity {
                Activity::Fight(id) => {
                    assert!(fighter.is_on(world.colosseum(id).unwrap().continent));
                    home_fights += 1;
                }
                Activity::Travel(_) => abroad += 1,
                _ => {}
            }
        }
    }
    assert!(
        home_fights > 10 * abroad,
        "{home_fights} at home, {abroad} abroad"
    );
}

#[test]
fn a_week_follows_the_decisions_and_moves_on() {
    let data = data();
    let mut state = game(7, &data);
    let decisions = plan(Activity::Rest, false);
    let summary = next_week(&mut state, &decisions, &data);
    assert_eq!(summary.reports.len(), 1);
    assert_eq!(
        summary.reports[0].as_ref().unwrap().plan,
        decisions.plans[0]
    );
    assert_eq!(state.week, 2);
}

#[test]
fn missing_plans_follow_the_suggestion() {
    let data = data();
    let mut by_default = game(7, &data);
    let mut suggested = by_default.clone();
    let decisions = suggested.suggested_decisions(&data);
    next_week(&mut by_default, &Decisions::default(), &data);
    next_week(&mut suggested, &decisions, &data);
    assert_eq!(by_default, suggested);
}

#[test]
fn the_week_goes_on_without_active_fighters() {
    let data = data();
    let mut state = game(7, &data);
    state.fighters[0].status = Status::Dead;
    let before = state.clone();
    let summary = next_week(&mut state, &Decisions::default(), &data);
    assert_eq!(summary.reports, [None]);
    assert_eq!(summary.ledger, []);
    assert_eq!((state.week, state.fighters), (2, before.fighters));
    assert_eq!(state.money, before.money);
}
