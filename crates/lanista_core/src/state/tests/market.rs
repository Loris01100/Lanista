//! Free agents, buying and selling, relations between clubs and pacts.

use super::*;

#[test]
fn a_free_agent_joins_for_nothing_and_plays_the_week() {
    let data = data();
    let mut state = game(7, &data);
    state.fighters[0].status = Status::Dead;
    state.money = -100;
    let agent = state.free_agents[2].clone();
    let signing = moves(&[sign(&state, 2, &data)]);
    let summary = next_week(&mut state, &signing, &data);
    assert_eq!(summary.market, [MarketNews::Signed(1)]);
    assert_eq!(state.fighters.len(), 2);
    assert!(summary.reports[1].is_some());
    assert_eq!(state.fighters[1].status, Status::Active);
    assert_eq!(state.fighters[1].potential, agent.potential);
    // Off the market, its entry kept.
    assert_eq!(state.free_agents[2].status, Status::Sold);
    assert!(!state.may_move(sign(&state, 2, &data), &data));
}

#[test]
fn a_fighter_from_another_continent_travels_to_its_new_club_for_nothing() {
    let data = data();
    let mut state = game(7, &data);
    state.free_agents[2].location = Some(Continent::Asia);
    let signing = moves(&[sign(&state, 2, &data)]);
    let summary = next_week(&mut state, &signing, &data);
    let week = summary.reports[1].as_ref().unwrap();
    assert_eq!(week.plan.activity, Activity::Travel(state.continent));
    assert!(
        flows(&summary)
            .iter()
            .all(|&(flow, _)| flow != Flow::Travel)
    );
    let arrived = &state.fighters[1];
    assert_eq!(arrived.location, Some(state.continent));
    assert!(!arrived.homebound);
}

#[test]
fn a_full_club_signs_no_one() {
    let data = data();
    let mut state = game(7, &data);
    // The first free agent on the market.
    let hire = |state: &GameState| {
        let a = (0..state.free_agents.len())
            .find(|&a| state.free_agents[a].status == Status::Active)
            .unwrap();
        moves(&[sign(state, a, &data)])
    };
    let max = usize::try_from(data.economy.max_fighters).unwrap();
    for _ in 0..max + 2 {
        let decisions = hire(&state);
        next_week(&mut state, &decisions, &data);
    }
    assert_eq!(state.active_fighters(), max);
    assert!(!state.can_hire(&data));
    // A fighter gone leaves a place.
    state.fighters[0].status = Status::Retired;
    assert!(state.can_hire(&data));
    let decisions = hire(&state);
    next_week(&mut state, &decisions, &data);
    assert_eq!(state.active_fighters(), max);
    // Several signings in a week sign the free agents chosen, in order.
    let mut state = game(7, &data);
    let (first, third) = (state.free_agents[0].clone(), state.free_agents[2].clone());
    let signings = moves(&[sign(&state, 2, &data), sign(&state, 0, &data)]);
    next_week(&mut state, &signings, &data);
    assert_eq!(state.fighters[1].potential, third.potential);
    assert_eq!(state.fighters[2].potential, first.potential);
}

#[test]
fn a_rival_fighter_is_bought_by_negotiation() {
    let data = data();
    let mut state = game(1, &data);
    state.money = 10_000;
    let target = RivalId {
        club: 2,
        fighter: 0,
    };
    let asking = state.asking_price(target, &data).unwrap();
    let wanted = state.rival_fighter(target).unwrap().clone();
    // Far too low: refused.
    let summary = next_week(
        &mut state,
        &moves(&[Move::Offer(target, asking / 2)]),
        &data,
    );
    assert_eq!(summary.market, [MarketNews::ClubRefused(target)]);
    // Close: the club asks its price.
    let asking = state.asking_price(target, &data).unwrap();
    let close = asking * 9 / 10;
    let summary = next_week(&mut state, &moves(&[Move::Offer(target, close)]), &data);
    let Some((countered, asked)) = state.counter_offer else {
        panic!("a counter-offer, not {:?}", summary.market);
    };
    assert_eq!(summary.market, [MarketNews::Countered(target, asked)]);
    assert_eq!(countered, target);
    // Above its price (which a week may move): the club accepts, then the fighter
    // decides. Too tired to fight that week, so that it does not die before.
    state.rivals[2].fighters[0].form = crate::fighter::form::Form::new(10);
    let before = state.money;
    let asked = asked + 500;
    let summary = next_week(&mut state, &moves(&[Move::Offer(target, asked)]), &data);
    match summary.market[..] {
        [
            MarketNews::Bought {
                from,
                fighter,
                price,
            },
        ] => {
            assert_eq!((from, fighter, price), (target, 1, asked));
            assert_eq!(state.fighters[1].potential, wanted.potential);
            assert_eq!(state.rival_fighter(target).unwrap().status, Status::Sold);
            assert!(flows(&summary).contains(&(Flow::Purchase, -i64::from(asked))));
            assert!(state.money < before);
            assert_eq!(reasons(&state, 2), [Reason::Bought { fighter: 1 }]);
            // A merchant forgives when the price is right.
            let merchant = data.world.profiles.get(Profile::Merchant);
            let points =
                data.world.relations.deal * i32::try_from(merchant.deal_percent).unwrap() / 100;
            let decay = i32::try_from(data.world.relations.decay).unwrap();
            assert_eq!(state.relation(2), points - decay);
        }
        [MarketNews::FighterRefused(from)] => assert_eq!(from, target),
        ref news => panic!("bought or refused, not {news:?}"),
    }
    // No offer beyond the club's money.
    state.money = 10;
    assert!(!state.may_move(Move::Offer(target, 11), &data));
}

#[test]
fn a_listed_fighter_fights_on_until_sold() {
    let data = data();
    let mut state = game(7, &data);
    let list = moves(&[Move::List(0)]);
    let train = Decisions {
        plans: vec![WeekPlan {
            activity: Activity::Train,
            care: false,
            refused: Refused::NONE,
            loadout: 0,
            focus: None,
        }],
        orders: Vec::new(),
        moves: list.moves.clone(),
        ..Decisions::default()
    };
    // A merchant in debt cannot keep its reserve.
    state.rivals[2].money = -1000;
    let summary = next_week(&mut state, &train, &data);
    let report = summary.reports[0].as_ref().unwrap();
    assert_eq!(report.plan.activity, Activity::Train);
    assert_eq!(state.transfer_list, [0]);
    // Each club with a place and its reserve after paying makes an offer.
    let offers: Vec<usize> = state.sale_offers.iter().map(|o| o.rival).collect();
    assert_eq!(offers, [0, 1]);
    let worth = value(&state.fighters[0], &data.economy.market);
    let aggressive = data.world.profiles.get(Profile::Aggressive);
    let offer = *state.sale_offers.iter().find(|o| o.rival == 1).unwrap();
    assert_eq!(offer.price, percent_of(worth, aggressive.buy_percent));
    // A full club makes none, even if some of its fighters die this week.
    let mut full = state.clone();
    let roster = &full.rivals[1].fighters;
    let extra = roster
        .iter()
        .find(|f| f.status == Status::Active)
        .unwrap()
        .clone();
    full.rivals[1].fighters.extend(vec![extra; 6]);
    full.sale_offers.clear();
    next_week(&mut full, &Decisions::default(), &data);
    assert!(full.sale_offers.iter().all(|o| o.rival != 1));
    // Accepted: sold, and the fighter joins its new club.
    let sold = state.fighters[0].clone();
    let accept = moves(&[Move::AcceptOffer {
        fighter: 0,
        rival: 1,
    }]);
    let summary = next_week(&mut state, &accept, &data);
    assert_eq!(summary.market, [MarketNews::Sold(offer)]);
    assert_eq!(flows(&summary), [(Flow::Sale, i64::from(offer.price))]);
    assert_eq!(summary.reports, [None]);
    assert_eq!(state.fighters[0].status, Status::Sold);
    assert_eq!(state.transfer_list, Vec::<usize>::new());
    assert_eq!(reasons(&state, 1), [Reason::Sold { fighter: 0 }]);
    assert!(
        state.rivals[1]
            .fighters
            .iter()
            .any(|f| f.potential == sold.potential)
    );
}

#[test]
fn a_club_offers_unasked_for_a_fighter_not_kept() {
    let mut data = data();
    let market = &mut data.economy.market;
    market.unsolicited_percent = 100;
    market.unsolicited_max_percent = 100;
    let mut state = game(7, &data);
    // Too tired to fight, so that it does not die before the offers.
    state.fighters[0].form = crate::fighter::form::Form::new(10);
    next_week(&mut state, &Decisions::default(), &data);
    // Not listed: a single club offers, its gamble on top of its price.
    let [offer] = state.sale_offers[..] else {
        panic!("{:?}", state.sale_offers);
    };
    let profile = state.rivals[offer.rival].rules(&data);
    let worth = value(&state.fighters[0], &data.economy.market);
    let price = percent_of(
        percent_of(worth, profile.buy_percent),
        profile.unsolicited_percent,
    );
    assert_eq!(offer.price, price);
    // Kept: no offer, and it may not be listed until for sale again.
    next_week(&mut state, &moves(&[Move::Keep(0)]), &data);
    assert_eq!(state.kept, [0]);
    assert_eq!(state.sale_offers, []);
    assert!(!state.may_move(Move::List(0), &data));
    next_week(&mut state, &moves(&[Move::Unkeep(0)]), &data);
    assert_eq!(state.kept, Vec::<usize>::new());
    assert_eq!(state.sale_offers.len(), 1);
}

#[test]
fn a_club_s_standing_sets_its_prices_and_challenges() {
    let data = data();
    let standings = &data.world.relations.standings;
    let mut state = game(7, &data);
    let target = RivalId {
        club: 2,
        fighter: 0,
    };
    let asking = state.asking_price(target, &data).unwrap();
    assert_eq!(state.price_to_player(target, &data), Some(asking));
    let set = |state: &mut GameState, standing: Standing| {
        // Above its lowest, so that a week fading it keeps it.
        state.relations.entry(2).or_default().score = standings.get(standing).from + 5;
    };
    // A friend asks less of the player, and offers more for its fighters.
    set(&mut state, Standing::Friend);
    let friend = standings.get(Standing::Friend).price_percent;
    assert_eq!(
        state.price_to_player(target, &data),
        Some(percent_of(asking, friend))
    );
    let mut listed = state.clone();
    next_week(&mut listed, &moves(&[Move::List(0)]), &data);
    let offer = listed.sale_offers.iter().find(|o| o.rival == 2).unwrap();
    let worth = value(&listed.fighters[0], &data.economy.market);
    let merchant = data.world.profiles.get(Profile::Merchant);
    let price = percent_of(worth, merchant.buy_percent);
    assert_eq!(
        u64::from(offer.price),
        u64::from(price) * 100 / u64::from(friend)
    );
    // A rival trades nothing with the player.
    set(&mut state, Standing::Rival);
    assert_eq!(state.price_to_player(target, &data), None);
    state.money = 10_000;
    assert!(!state.may_move(Move::Offer(target, asking * 2), &data));
    next_week(&mut state, &moves(&[Move::List(0)]), &data);
    assert!(state.sale_offers.iter().all(|o| o.rival != 2));
    assert!(state.sale_offers.iter().any(|o| o.rival != 2));
}

#[test]
fn a_hostile_club_accepts_the_player_s_challenges_more_willingly() {
    let data = data();
    let mut state = top_of_rome(&data);
    let rome = ColosseumId(1);
    let rival = ranked(&state, 3);
    let mut hostile = state.clone();
    let points = data.world.relations.standings.rival.from;
    hostile.relations.entry(rival.club).or_default().score = points;
    // Some Elo gap refused by a neutral club is accepted by a rival one, never the
    // other way round.
    let mut accepted = false;
    for elo in (1100..2000).step_by(10) {
        state.colosseums[1].ranking[0].elo = elo;
        hostile.colosseums[1].ranking[0].elo = elo;
        let neutral = state.may_challenge(0, rome, rival, &data);
        let angry = hostile.may_challenge(0, rome, rival, &data);
        assert!(angry || !neutral, "at {elo}");
        accepted |= angry && !neutral;
    }
    assert!(accepted);
}

#[test]
fn a_club_declares_a_rivalry_whose_fights_draw_a_crowd() {
    let data = data();
    let mut state = top_of_rome(&data);
    let rome = ColosseumId(1);
    let rival = ranked(&state, 7);
    let mut rivals = state.clone();
    rivals.relations.entry(rival.club).or_default().score = -70;
    let week = rivals.week;
    let challenge = plan(Activity::Challenge(rome, rival), false);
    // Declared at the end of a week: that week's fight is still an ordinary one.
    let summary = next_week(&mut rivals, &challenge, &data);
    let first = next_week(&mut state, &challenge, &data);
    assert_eq!(flows(&summary), flows(&first));
    assert!(rivals.is_rival(rival.club));
    assert_eq!(rivals.standing(rival.club, &data), Standing::Rival);
    let declared = News {
        week,
        what: WorldNews::Rivalry(rival.club, true),
    };
    assert!(rivals.news.contains(&declared));
    // The next fight against its fighters brings more receipts and fame.
    let mut neutral = rivals.clone();
    neutral.relations.remove(&rival.club);
    let other = (1..rivals.colosseums[1].ranking.len())
        .map(|rank| ranked(&rivals, rank))
        .find(|&id| id.club == rival.club && neutral.may_challenge(0, rome, id, &data))
        .unwrap();
    let challenge = plan(Activity::Challenge(rome, other), false);
    let receipts = |summary: &WeekSummary| {
        flows(summary)
            .into_iter()
            .find(|&(flow, _)| flow == Flow::Receipts)
            .map(|(_, amount)| u32::try_from(amount).unwrap())
    };
    let fame_change = |summary: &WeekSummary| {
        let report = summary.reports[0].as_ref().unwrap();
        report.fight.as_ref().unwrap().fame_change
    };
    let crowd = next_week(&mut rivals, &challenge, &data);
    let usual = next_week(&mut neutral, &challenge, &data);
    let rivalry = &data.world.relations.rivalry;
    assert_eq!(
        receipts(&crowd),
        receipts(&usual).map(|r| percent_of(r, rivalry.receipts_percent))
    );
    let bonus = i32::try_from(rivalry.fame).unwrap();
    assert_eq!(fame_change(&crowd), fame_change(&usual) + bonus);
    // Forgiven well above a rival's score, it ends the rivalry.
    rivals.relations.get_mut(&rival.club).unwrap().score = crate::relations::MAX_SCORE;
    let week = rivals.week;
    next_week(&mut rivals, &plan(Activity::Rest, false), &data);
    assert!(!rivals.is_rival(rival.club));
    let ended = News {
        week,
        what: WorldNews::Rivalry(rival.club, false),
    };
    assert!(rivals.news.contains(&ended));
}

#[test]
fn a_pact_between_the_club_s_fighter_and_a_rival_one_moves_its_club() {
    let rival = RivalId {
        club: 2,
        fighter: 4,
    };
    let entries = [
        Contender::Rival(rival),
        Contender::FreeAgent(0),
        Contender::Club(1),
        Contender::Club(0),
    ];
    let pact = |a, b, betrayer| Pact { a, b, betrayer };
    let kept = Reason::PactKept { fighter: 1, rival };
    let betrayed = Reason::Betrayed { fighter: 1, rival };
    assert_eq!(pact_reason(&entries, pact(0, 2, None)), Some((2, kept)));
    assert_eq!(
        pact_reason(&entries, pact(2, 0, Some(2))),
        Some((2, betrayed))
    );
    assert_eq!(pact_reason(&entries, pact(0, 2, Some(0))), None);
    assert_eq!(pact_reason(&entries, pact(1, 2, None)), None);
    assert_eq!(pact_reason(&entries, pact(2, 3, None)), None);
}

#[test]
fn a_melee_with_an_unknown_entry_begins_nobody_s_week() {
    let data = data();
    let mut state = game(7, &data);
    state.fighters[0].injuries.push(Injury {
        location: Location::Body,
        severity: Severity::Medium,
        weeks_left: 4,
    });
    let before = state.clone();
    let wanted = plan(Activity::Melee(ColosseumId(0)), true).plans;
    let entries = [Contender::Club(0), Contender::FreeAgent(usize::MAX)];
    let played = melee_entries(
        &mut state,
        &entries,
        (&wanted, Floor::new(ArenaKind::Sand, Element::Sand)),
        StaffEffects::default(),
        &data,
    );
    assert!(played.is_none());
    assert_eq!(state, before);
}

#[test]
fn a_released_fighter_becomes_a_free_agent() {
    let data = data();
    let mut state = game(7, &data);
    let released = state.fighters[0].clone();
    let summary = next_week(&mut state, &moves(&[Move::Release(0)]), &data);
    assert_eq!(summary.market, [MarketNews::Released(0)]);
    assert_eq!(summary.ledger, []);
    assert_eq!(state.fighters[0].status, Status::Released);
    let on_market = state
        .free_agents
        .iter()
        .chain(state.rivals.iter().flat_map(|r| &r.fighters))
        .any(|f| f.potential == released.potential);
    assert!(on_market);
    assert!(!state.may_move(Move::Release(0), &data));
    assert!(!state.may_move(Move::List(0), &data));
}

#[test]
fn observing_a_fighter_reveals_more_of_it() {
    let data = data();
    let mut state = game(7, &data);
    let target = RivalId {
        club: 1,
        fighter: 4,
    };
    let observe = moves(&[Move::Observe(Target::Rival(target))]);
    next_week(&mut state, &observe, &data);
    next_week(&mut state, &observe, &data);
    assert_eq!(state.rival_fighter(target).unwrap().observed_weeks, 2);
}
