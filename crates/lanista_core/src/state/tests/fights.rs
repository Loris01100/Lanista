//! Fights, titles and challenges.

use super::*;

#[test]
fn a_fight_brings_receipts_and_the_winner_s_prize_and_costs_the_win_bonus() {
    let data = data();
    let colosseum = &data.world.colosseums[0].purses;
    // Even a broke club can fight: the first colosseum is free.
    let mut state = game(2, &data);
    state.money = 0;
    // Past the season's opening, whose melees pay by place, not gate receipts.
    state.week = 2;
    // Twice as strong as a generated fighter, so that it wins some.
    state.fighters[0].stats = state.fighters[0].stats.map(|v| v * 2);
    state.fighters[0].contract.as_mut().unwrap().win_bonus = 7;
    let mut won = false;
    for _ in 0..20 {
        let summary = next_week(
            &mut state,
            &plan(Activity::Fight(ColosseumId(0)), false),
            &data,
        );
        let Some(fight) = summary.reports[0].as_ref().and_then(|r| r.fight.as_ref()) else {
            break;
        };
        let flows = flows(&summary);
        assert!(flows.iter().any(|&(flow, amount)| flow == Flow::Receipts
            && amount >= i64::from(colosseum.receipts_base)));
        let prize = (Flow::WinPrize, i64::from(colosseum.win_prize));
        assert_eq!(flows.contains(&prize), fight.result == FightResult::Won);
        let bonus = (Flow::WinBonus, -7);
        assert_eq!(flows.contains(&bonus), fight.result == FightResult::Won);
        won |= fight.result == FightResult::Won;
    }
    assert!(won, "a strong fighter wins a fight in 20 weeks");
}

#[test]
fn a_fight_meets_a_rival_fighter_and_moves_both_elo() {
    let data = data();
    let rules = &data.world;
    let mut state = game(7, &data);
    // Past the season's opening, whose melees keep the rival fighters busy.
    state.week = 2;
    let rome = ColosseumId(1);
    // Shown before the week: the opponent is one of them.
    let (c, likely) = state
        .likely_opponents(0, Activity::Fight(rome), &data)
        .unwrap();
    assert_eq!(c, 1);
    let likely: Vec<_> = (likely.iter())
        .map(|&o| state.rosters().fighter(o).unwrap().potential)
        .collect();
    assert_eq!(state.likely_opponents(0, Activity::Rest, &data), None);
    let summary = next_week(&mut state, &plan(Activity::Fight(rome), false), &data);
    let fight = summary.reports[0].as_ref().unwrap().fight.as_ref().unwrap();
    assert!(likely.contains(&fight.opponent().unwrap().potential));
    let fee = i64::from(rules.colosseums[1].purses.entry_fee);
    assert_eq!(flows(&summary)[0], (Flow::EntryFee, -fee));
    let rome = &state.colosseums[1];
    let club = rome.elo(Contender::Club(0), rules);
    assert_eq!(club > rules.elo_start, fight.result == FightResult::Won);
    let opponent = state
        .rivals
        .iter()
        .flat_map(|r| &r.fighters)
        .position(|f| Some(f.potential) == fight.opponent().map(|o| o.potential));
    assert!(opponent.is_some());
    // Rome's ranking before the fight is kept, to set against the one after it.
    let [(id, before)] = summary.rankings_before.as_slice() else {
        panic!("{:?}", summary.rankings_before);
    };
    assert_eq!(*id, ColosseumId(1));
    assert_ne!(*before, state.colosseums[1].ranking);
}

#[test]
fn the_top_of_the_ranking_fights_for_the_title() {
    let data = data();
    let mut state = top_of_rome(&data);
    let champion = state.colosseums[1].champion.unwrap();
    let title = plan(Activity::TitleFight(ColosseumId(1)), false);
    let summary = next_week(&mut state, &title, &data);
    let report = summary.reports[0].as_ref().unwrap();
    let fight = report.fight.as_ref().unwrap();
    // Free to enter, and as tiring as a defense.
    assert!(
        flows(&summary)
            .iter()
            .all(|&(flow, _)| flow != Flow::EntryFee)
    );
    if state.fighters[0].status == Status::Active {
        assert_eq!(state.fighters[0].form.value(), 70);
    }
    let (c, news) = summary.titles[0];
    assert_eq!(c, 1);
    let TitleNews::Fight {
        champion: holder,
        challenger,
        result,
    } = news
    else {
        panic!("a title fight, not {news:?}");
    };
    assert_eq!((holder, challenger), (champion, Contender::Club(0)));
    assert_eq!(result, opposite(fight.result));
    let won = fight.result == FightResult::Won;
    assert_eq!(
        state.colosseums[1].champion == Some(Contender::Club(0)),
        won
    );
    assert_eq!(state.colosseums[1].title_since, 1);
    // Its club holds it against the player.
    let Contender::Rival(held) = champion else {
        panic!("a rival champion, not {champion:?}");
    };
    let taken = Reason::TitleTaken {
        fighter: 0,
        colosseum: 1,
    };
    assert_eq!(reasons(&state, held.club).contains(&taken), won);
    // Rome's title is news only if it changes hands.
    let told = (state.news.iter())
        .filter(|n| matches!(n.what, WorldNews::Title(1, _)))
        .map(|n| (n.week, n.what));
    let changed = won.then_some((1, WorldNews::Title(1, news)));
    assert_eq!(told.collect::<Vec<_>>(), Vec::from_iter(changed));
}

#[test]
fn the_club_s_champion_defends_and_earns_the_bonus() {
    let data = data();
    let mut state = top_of_rome(&data);
    state.colosseums[1].champion = Some(Contender::Club(0));
    let title = plan(Activity::TitleFight(ColosseumId(1)), false);
    let summary = next_week(&mut state, &title, &data);
    let Some(&(
        1,
        TitleNews::Fight {
            champion, result, ..
        },
    )) = summary.titles.first()
    else {
        panic!("a title fight, not {:?}", summary.titles);
    };
    assert_eq!(champion, Contender::Club(0));
    let bonus = (
        Flow::ChampionBonus,
        i64::from(data.world.colosseums[1].purses.champion_bonus),
    );
    assert_eq!(flows(&summary).contains(&bonus), title_kept(result));
    // No title fight for whoever may not have one: a week of rest (on a fresh world:
    // the defense may have left the fighter dead).
    let mut state = top_of_rome(&data);
    let summary = next_week(
        &mut state,
        &plan(Activity::TitleFight(ColosseumId(0)), false),
        &data,
    );
    assert_eq!(
        summary.reports[0].as_ref().unwrap().plan.activity,
        Activity::Rest
    );
}

#[test]
fn orders_given_hold_from_week_to_week() {
    let data = data();
    let mut state = game(7, &data);
    let mut decisions = state.suggested_decisions(&data);
    decisions.orders[0].activity = Duty::Train;
    next_week(&mut state, &decisions, &data);
    assert_eq!(state.fighters[0].orders.activity, Duty::Train);
    // Fit, it trains, as told, the week after and the one after that.
    for _ in 0..2 {
        let f = &mut state.fighters[0];
        (f.form, f.illness) = (crate::fighter::form::Form::full(), None);
        f.injuries.clear();
        assert_eq!(state.suggested_plan(0, &data).activity, Activity::Train);
        let decisions = state.suggested_decisions(&data);
        next_week(&mut state, &decisions, &data);
    }
}

#[test]
fn the_suggestion_defends_a_title_before_its_deadline() {
    let data = data();
    let mut state = game(7, &data);
    state.colosseums[1].champion = Some(Contender::Club(0));
    let deadline = state.colosseums[1].defense_deadline(&data.world);
    // The season opens with its melee, where it would have fought.
    assert_eq!(
        state.suggested_plan(0, &data).activity,
        Activity::Melee(ColosseumId(0))
    );
    state.week = deadline - 1;
    state.fighters[0].form = crate::fighter::form::Form::full();
    assert_eq!(
        state.suggested_plan(0, &data).activity,
        Activity::TitleFight(ColosseumId(1))
    );
    // Told to let it go: it follows its orders.
    state.fighters[0].orders.forfeit = true;
    assert!(!matches!(
        state.suggested_plan(0, &data).activity,
        Activity::TitleFight(_)
    ));
    state.fighters[0].orders.forfeit = false;
    // Too tired to fight: rest, and the title will be lost.
    state.fighters[0].form = crate::fighter::form::Form::new(10);
    assert_eq!(state.suggested_plan(0, &data).activity, Activity::Rest);
}

#[test]
fn rival_champions_defend_without_the_player() {
    let data = data();
    let mut state = game(1, &data);
    let rest = plan(Activity::Rest, false);
    let mut fights = 0;
    for _ in 0..12 {
        let summary = next_week(&mut state, &rest, &data);
        fights += summary
            .titles
            .iter()
            .filter(|(_, n)| matches!(n, TitleNews::Fight { .. }))
            .count();
    }
    // Two colosseums, a defense every ten weeks: week 11.
    assert_eq!(fights, 2);
}

#[test]
fn a_challenge_meets_the_chosen_rival_if_its_club_accepts() {
    let data = data();
    let rules = &data.world;
    let mut state = top_of_rome(&data);
    let rome = ColosseumId(1);
    let rival = ranked(&state, 7);
    assert!(state.may_challenge(0, rome, rival, &data));
    let before = state.rival_fighter(rival).unwrap().clone();
    let summary = next_week(
        &mut state,
        &plan(Activity::Challenge(rome, rival), false),
        &data,
    );
    let report = summary.reports[0].as_ref().unwrap();
    assert_eq!(report.plan.activity, Activity::Challenge(rome, rival));
    let fight = report.fight.as_ref().unwrap();
    assert_eq!(fight.opponent(), Some(&before));
    let fee = i64::from(rules.colosseums[1].purses.entry_fee);
    assert_eq!(flows(&summary)[0], (Flow::EntryFee, -fee));
    if state.rival_fighter(rival).unwrap().status == Status::Active {
        assert_ne!(
            state.colosseums[1].elo(Contender::Rival(rival), rules),
            rules.elo_start
        );
    }
    // Beaten or killed, its club holds it against the player.
    let why = match (fight.result, state.rival_fighter(rival).unwrap().status) {
        (_, Status::Dead) => vec![Reason::Killed {
            fighter: 0,
            victim: rival,
        }],
        (FightResult::Won, _) => vec![Reason::Beaten { fighter: 0, rival }],
        _ => Vec::new(),
    };
    assert_eq!(reasons(&state, rival.club), why);
    // Far ahead in Elo, no rival fighter accepts: a week of rest.
    let other = ranked(&state, 3);
    state.colosseums[1].ranking[0].elo = 2000;
    if state.colosseums[1].ranking[0].contender == Contender::Club(0) {
        assert!(!state.may_challenge(0, rome, other, &data));
        let summary = next_week(
            &mut state,
            &plan(Activity::Challenge(rome, other), false),
            &data,
        );
        assert_eq!(
            summary.reports[0].as_ref().unwrap().plan.activity,
            Activity::Rest
        );
    }
}

#[test]
fn an_outsider_meets_one_club_fighter_in_a_title_fight_or_a_challenge() {
    let data = data();
    let rome = ColosseumId(1);
    // Two club fighters at the top of Rome's ranking.
    let two_at_the_top = || {
        let mut state = top_of_rome(&data);
        let twin = state.fighters[0].clone();
        state.fighters.push(twin);
        let rating = crate::colosseum::Rating {
            contender: Contender::Club(1),
            elo: 1100,
        };
        state.colosseums[1].ranking.insert(1, rating);
        state
    };
    let both = |activity| Decisions {
        plans: vec![plan(activity, false).plans[0]; 2],
        ..Decisions::default()
    };
    let mut state = two_at_the_top();
    assert!(state.title_opponent(1, rome, &data).is_some());
    let summary = next_week(&mut state, &both(Activity::TitleFight(rome)), &data);
    let fights = (summary.titles.iter())
        .filter(|(c, n)| *c == 1 && matches!(n, TitleNews::Fight { .. }))
        .count();
    assert_eq!(fights, 1);
    let second = summary.reports[1].as_ref().unwrap();
    assert_eq!(second.plan.activity, Activity::Rest);

    let mut state = two_at_the_top();
    let rival = ranked(&state, 8);
    assert!((0..2).all(|i| state.may_challenge(i, rome, rival, &data)));
    let summary = next_week(&mut state, &both(Activity::Challenge(rome, rival)), &data);
    let first = summary.reports[0].as_ref().unwrap();
    assert_eq!(first.plan.activity, Activity::Challenge(rome, rival));
    let second = summary.reports[1].as_ref().unwrap();
    assert_eq!(second.plan.activity, Activity::Rest);
    assert!(second.fight.is_none());
}

#[test]
fn a_club_that_cannot_pay_rome_rests() {
    let data = data();
    let mut state = game(7, &data);
    state.money = 0;
    let summary = next_week(
        &mut state,
        &plan(Activity::Fight(ColosseumId(1)), false),
        &data,
    );
    assert_eq!(
        summary.reports[0].as_ref().unwrap().plan.activity,
        Activity::Rest
    );
    // Nor can it fight in a colosseum missing from the data.
    let summary = next_week(
        &mut state,
        &plan(Activity::Fight(ColosseumId(9)), false),
        &data,
    );
    assert_eq!(
        summary.reports[0].as_ref().unwrap().plan.activity,
        Activity::Rest
    );
}
