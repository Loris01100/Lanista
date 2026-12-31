use lanista_core::combat::Vec2;
use lanista_core::duel::play;
use lanista_core::log::Report;
use lanista_core::market::Move;
use lanista_core::relations::{Change, Reason, Standing};
use lanista_core::staff::{Candidate, Person, Role, Scouting, Staff, StaffMove};
use lanista_core::state::News;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;

use super::*;
use crate::texts::condition_text;
use crate::texts::{building_name, class_name, injury_text, loadout_name};
use crate::texts::{
    club_name as rival_club_name, date_in_sentence, free_agent_name, named_club, potential_text,
    range_texts, staff_text, stage_name, unsellable_text, weeks_left_text,
};
use crate::title_screen::TitleScreen;
use colosseums::reign_text;
use lanista_core::colosseum::{Reign, ReignEnd, TitleLoss, TitleNews};
use lanista_core::fighter::career::{CareerFighter, Duty, WeekPlan};
use lanista_core::fighter::equipment::Refused;
use lanista_core::fighter::fame::FightResult;
use lanista_core::fighter::form::Form;
use lanista_core::fighter::injury::Severity;
use lanista_core::market::{ease_seen, personality_seen};
use lanista_core::state::WorldNews;

fn screen(seed: u64) -> ClubScreen {
    let data = Rc::new(DesignData::load().unwrap());
    let state = GameState::new(seed, &data);
    ClubScreen::new(data, state, None, Bindings::new(Vec::new()))
}

/// The game of `seed`, saved in `folder`.
fn saved_screen(seed: u64, data: &Rc<DesignData>, folder: &std::path::Path) -> ClubScreen {
    let state = GameState::new(seed, data);
    let folder = Some(folder.to_path_buf());
    ClubScreen::new(Rc::clone(data), state, folder, Bindings::new(Vec::new()))
}

/// What « Continuer » opens at the next launch.
fn resume(data: &Rc<DesignData>, folder: &std::path::Path) -> Option<ClubScreen> {
    let folder = Some(folder.to_path_buf());
    TitleScreen::new(Rc::clone(data), folder, Bindings::new(Vec::new())).resume()
}

/// What `career --seed <seed> --weeks <weeks>` plays: the suggested decisions.
fn tool_career(seed: u64, weeks: u64) -> GameState {
    let data = DesignData::load().unwrap();
    let mut state = GameState::new(seed, &data);
    for _ in 0..weeks {
        next_week(&mut state, &Decisions::default(), &data);
    }
    state
}

#[test]
fn ten_weeks_on_screen_are_the_tool_s_ten_weeks() {
    for seed in [7, 0, 1, 42] {
        let mut screen = screen(seed);
        for _ in 0..10 {
            screen.next_week();
        }
        assert_eq!(screen.state, tool_career(seed, 10), "seed {seed}");
        assert_eq!(screen.state.week, 11);
    }
}

#[test]
fn the_debug_console_gives_money_skips_weeks_and_forces_a_fight() {
    let mut screen = screen(7);
    let money = screen.state.money;
    screen.run_debug(debug::Command::Money(-500));
    assert_eq!(screen.state.money, money - 500);
    screen.run_debug(debug::Command::Weeks(3));
    assert_eq!(screen.state.week, 4);
    assert_eq!(screen.to_watch.len(), 0);
    screen.run_debug(debug::Command::Fight(Some(0)));
    assert_eq!(screen.state.week, 5);
    assert_ne!(screen.to_watch.len(), 0);
}

#[test]
fn a_fight_week_queues_the_fight_and_sums_it_up() {
    // A world whose fighter lives to a duel and a challenge.
    const SEED: u64 = 2;
    let mut screen = screen(SEED);
    let first = screen.state.fighters[0].clone();
    // The season opens with Arles' melee, where its fighter would have fought.
    assert_eq!(
        screen.decisions.plans[0].activity,
        Activity::Melee(ColosseumId(0))
    );
    screen.next_week();
    assert_eq!(screen.view, View::Fights);
    let Watched {
        arena: mut fight,
        cast,
    } = screen.to_watch.remove(0);
    let survivors = cast.survivors;
    let report = &screen.fights[0];
    let melee = &report.fight;
    assert!(melee.is_melee());
    assert_eq!(fight.tick, 0);
    assert_eq!(fight.fighters.len(), melee.setup.fighters.len());
    let survived = melee.survived_fatal_blow.iter().filter(|&&s| s).count();
    assert_eq!(survivors.len(), survived);
    let me = usize::try_from(melee.me.0).unwrap();
    assert_eq!(fight.fighters[me].stats, {
        let at = Vec2::new(0.0, 0.0);
        first
            .combat_fighter(melee.me, Refused::NONE, &screen.data, at)
            .stats
    });
    play(&mut fight);
    assert!(fight.is_over() || fight.tick == fight.max_ticks);
    // The summary tells the very melee that was watched, which cost 30 form.
    assert_eq!(report.fight.report, Report::new(&fight));
    assert_eq!(report.form, (100, 70));
    // A duel week afterwards: one opponent, watched as fought.
    while screen.decisions.plans[0].activity != Activity::Fight(ColosseumId(0)) {
        assert!(screen.state.week < 10, "no fight");
        screen.next_week();
    }
    screen.next_week();
    let mut duel = screen.to_watch.remove(0).arena;
    let report = &screen.fights[0];
    assert!(!report.fight.is_melee() && report.fight.opponent().is_some());
    play(&mut duel);
    assert_eq!(report.fight.report, Report::new(&duel));
    // It challenges a rival fighter whose club accepts: a fight against that
    // fighter.
    let state = &screen.state;
    let home = ColosseumId(0);
    let rival = state.colosseums[0]
        .active_ranking(state.rosters())
        .find_map(|r| match r.contender {
            Contender::Rival(r) if state.may_challenge(0, home, r, &screen.data) => Some(r),
            _ => None,
        })
        .expect("a rival fighter accepts");
    let resident = state.rival_fighter(rival).unwrap().clone();
    screen.decisions.plans[0].activity = Activity::Challenge(home, rival);
    screen.next_week();
    assert_eq!(screen.fights[0].fight.opponent(), Some(&resident));
    // Watched, that fighter is told by its name, its class and its Elo there.
    let cast = &screen.to_watch[0].cast;
    let class = class_name(&resident, &screen.data);
    let named = format!("{} ({class})", stage_name(&resident.name));
    assert_eq!(cast.names[1], named);
    // Found by its number: it may have changed club or left the ranking since.
    let rosters = screen.state.rosters();
    let elo = screen.state.colosseums[0]
        .ranking
        .iter()
        .find(|r| {
            rosters
                .fighter(r.contender)
                .is_some_and(|f| f.id == resident.id)
        })
        .map(|r| r.elo);
    assert_eq!(cast.elos[1], elo);
    // Presented as it went in: its class, loadout and records, armour on.
    let intro = &cast.intros[1];
    assert_eq!(intro.name, stage_name(&resident.name));
    assert_eq!(intro.class, class);
    assert_eq!(
        intro.loadout,
        loadout_name(&resident, resident.loadout, &screen.data)
    );
    assert_eq!(
        (intro.season, intro.career),
        (resident.season_record, resident.record)
    );
    assert!(!intro.no_armour);
    // A week of rest: nothing to watch, nothing to sum up.
    screen.decisions.plans[0].activity = Activity::Rest;
    screen.next_week();
    assert!(screen.to_watch.is_empty() && screen.fights.is_empty());
}

#[test]
fn a_melee_the_club_s_fighters_shared_is_watched_once_with_their_names() {
    let mut screen = screen(3);
    let mut rng = ChaCha8Rng::seed_from_u64(9);
    for _ in 0..2 {
        let f = CareerFighter::random(&mut rng, &screen.data);
        screen.state.fighters.push(f);
        screen.histories.push(Vec::new());
    }
    let melee = WeekPlan {
        activity: Activity::Melee(ColosseumId(0)),
        care: false,
        refused: Refused::NONE,
        loadout: 0,
        focus: None,
    };
    screen.decisions.plans = vec![melee; 3];
    screen.next_week();
    assert_eq!(screen.fights.len(), 3);
    assert_eq!(screen.to_watch.len(), 1);
    let cast = &screen.to_watch[0].cast;
    assert_eq!(cast.club.len(), 3);
    assert_eq!(cast.names.len(), screen.to_watch[0].arena.fighters.len());
    for report in &screen.fights {
        let i = report.fighter;
        let me = usize::try_from(report.fight.me.0).unwrap();
        let name = fighter_name(i, &screen.state.fighters[i], &screen.data);
        assert_eq!(cast.names[me], name);
    }
}

#[test]
fn refused_equipment_is_kept_from_week_to_week_and_told() {
    let mut screen = screen(7);
    let armour = Refused { armour: true };
    screen.decisions.plans[0].activity = Activity::Fight(ColosseumId(0));
    screen.decisions.plans[0].refused = armour;
    screen.next_week();
    assert_eq!(screen.decisions.plans[0].refused, armour);
    let lines = &screen.histories[0][0].1;
    assert!(lines[1].contains(", sans armure :"), "{lines:?}");
}

#[test]
fn orders_are_kept_from_week_to_week_and_an_exception_is_not() {
    let mut screen = screen(7);
    screen.decisions.orders[0].activity = Duty::Rest;
    screen.decisions.plans[0].activity = Activity::Train;
    screen.next_week();
    assert_eq!(screen.state.fighters[0].orders.activity, Duty::Rest);
    assert_eq!(screen.decisions.orders[0].activity, Duty::Rest);
    assert_eq!(screen.decisions.plans[0].activity, Activity::Rest);
}

#[test]
fn the_loadout_chosen_is_kept_from_week_to_week() {
    let mut screen = screen(7);
    let other = 1 - screen.state.fighters[0].loadout;
    screen.decisions.plans[0].loadout = other;
    screen.next_week();
    assert_eq!(screen.state.fighters[0].loadout, other);
    assert_eq!(screen.decisions.plans[0].loadout, other);
}

#[test]
fn the_week_is_told_in_the_menu_and_on_the_sheet() {
    // A game whose fighter lives through its first weeks.
    let mut screen = screen(2);
    for _ in 0..3 {
        screen.next_week();
    }
    let weeks: Vec<u64> = screen.histories[0].iter().map(|(week, _)| *week).collect();
    assert_eq!(weeks, [3, 2, 1]);
    let first = &screen.histories[0][2].1;
    assert_eq!(first[0], "Mêlée à Arles");
    assert!(first[1].starts_with("Mêlée à "), "{first:?}");
    assert!(
        first.iter().any(|l| l.starts_with("Forme 70 (-30)")),
        "{first:?}"
    );
    let (week, menu) = screen.last_week.as_ref().unwrap();
    assert_eq!(*week, 3);
    assert!(
        menu[0].starts_with("Argent ") && menu[0].contains("entretien -10"),
        "{menu:?}"
    );
    let name = fighter_name(0, &screen.state.fighters[0], &screen.data);
    assert!(menu[1].starts_with(&format!("{name} : ")), "{menu:?}");
}

#[test]
fn hired_staff_is_told_in_the_menu_and_paid() {
    let mut screen = screen(7);
    // Candidates exactly as their levels are, at the end of the market.
    let market = &mut screen.state.staff_market;
    for (role, level) in [(Role::Trainer, 2), (Role::Doctor, 1), (Role::Recruiter, 5)] {
        let person = Person::of_level(role, level, &screen.data.economy.staff).unwrap();
        screen.decisions.staff.push(StaffMove::Hire(market.len()));
        market.push(Candidate {
            person,
            weeks_left: 1,
        });
    }
    let market = &screen.state.staff_market;
    assert_eq!(
        staff_move_text(StaffMove::Hire(market.len() - 1), market),
        "Engager un recruteur de niveau 5"
    );
    assert_eq!(weeks_left_text(1), "dernière semaine");
    assert_eq!(weeks_left_text(3), "encore 3 semaines");
    let id = RivalId {
        club: 0,
        fighter: 0,
    };
    screen.decisions.moves = vec![Move::Observe(Target::Rival(id))];
    screen.next_week();
    let (_, menu) = screen.last_week.as_ref().unwrap();
    assert!(menu[0].contains("salaires -95, "), "{menu:?}");
    assert_eq!(
        menu[1..4],
        [
            "Entraîneur de niveau 2 engagé",
            "Médecin de niveau 1 engagé",
            "Recruteur de niveau 5 engagé"
        ]
    );
    // The next week's decisions keep the staff, with no new change.
    assert_eq!(screen.decisions.staff, []);
    // The recruiter sees the observed fighter's potential, personality and ease.
    let state = &screen.state;
    let scouting = state.scouting(&screen.data);
    let observed = state.rival_fighter(id).unwrap();
    assert_eq!(observed.observed_weeks, 1);
    assert_ne!(potential_text(observed, &scouting), "?");
    assert!(personality_seen(observed, &scouting));
    assert!(ease_seen(observed, &scouting));
    let unseen = &state.free_agents[0];
    assert!(!personality_seen(unseen, &scouting));
    assert!(!ease_seen(unseen, &scouting));
}

#[test]
fn the_sheet_s_buttons_lead_to_a_week_and_to_the_fighters_around() {
    let mut screen = screen(7);
    let (state, data) = (&screen.state, &*screen.data);
    let club = (state, &state.fighters[0]);
    let rest = Activity::Rest;
    let fight = WeekKind::Fight.week(rest, &[], club, data).unwrap();
    let home = fight.colosseum().and_then(|id| data.world.colosseum(id));
    assert!(home.is_some_and(|c| c.continent == state.continent));
    assert_eq!(WeekKind::Fight.week(fight, &[], club, data), Some(fight));
    assert_eq!(WeekKind::Melee.week(rest, &[], club, data), None);
    let melee = (Activity::Melee(ColosseumId(0)), String::new());
    let found = WeekKind::Melee.week(rest, std::slice::from_ref(&melee), club, data);
    assert_eq!(found, Some(melee.0));
    // A journey goes elsewhere; abroad, the fights are there, home is the first
    // journey, and there is no training.
    let travel = WeekKind::Travel.week(rest, &[], club, data).unwrap();
    let Activity::Travel(abroad) = travel else {
        panic!("{travel:?}");
    };
    assert_ne!(abroad, state.continent);
    let mut away = state.fighters[0].clone();
    away.arrive(abroad);
    let there = (state, &away);
    let fight = WeekKind::Fight.week(rest, &[], there, data).unwrap();
    let place = fight.colosseum().and_then(|id| data.world.colosseum(id));
    assert!(place.is_some_and(|c| c.continent == abroad));
    let back = WeekKind::Travel.week(rest, &[], there, data);
    assert_eq!(back, Some(Activity::Travel(state.continent)));
    assert_eq!(WeekKind::Train.week(rest, &[], there, data), None);
    // A former fighter between two others is passed over.
    let mut second = screen.state.fighters[0].clone();
    second.status = Status::Retired;
    screen.state.fighters.push(second);
    screen.state.fighters.push(screen.state.fighters[0].clone());
    assert_eq!(neighbours(&screen.state, 0), [None, Some(2)]);
    assert_eq!(neighbours(&screen.state, 2), [Some(0), None]);
}

#[test]
fn the_player_can_change_the_plan() {
    let mut screen = screen(7);
    screen.decisions.plans[0] = WeekPlan {
        activity: Activity::Rest,
        care: false,
        refused: Refused::NONE,
        loadout: 0,
        focus: None,
    };
    screen.next_week();
    assert_eq!(screen.to_watch, []);
    assert_eq!(screen.histories[0][0].1[0], "Repos");
    assert_eq!(screen.state.fighters[0].form, Form::full());
}

#[test]
fn a_free_agent_joins_the_club_once_the_last_fighter_is_gone() {
    let mut screen = screen(7);
    screen.state.fighters[0].status = Status::Retired;
    assert_eq!(
        alert_texts(&screen),
        ["Plus aucun combattant : recrutez un free agent au marché"]
    );
    screen.next_week();
    assert_eq!(screen.state.week, 2);
    assert_eq!(screen.histories[0], []);
    // The first free agent still on the market: the opening melee may have killed
    // one, or a rival club signed it.
    let agents = &screen.state.free_agents;
    let a = agents
        .iter()
        .position(|f| f.status == Status::Active)
        .unwrap();
    let signed = free_agent_name(a, &agents[a], &screen.data);
    screen.decisions.moves = vec![Move::Sign(
        a,
        GameState::asked_terms(&agents[a], &screen.data),
    )];
    screen.next_week();
    assert_eq!(screen.state.fighters.len(), 2);
    assert_eq!(screen.decisions.plans.len(), 2);
    assert_eq!(screen.histories[1].len(), 1);
    assert_eq!(screen.decisions.moves, []);
    let (_, overview) = screen.last_week.as_ref().unwrap();
    let name = fighter_name(1, &screen.state.fighters[1], &screen.data);
    assert_eq!(overview[1], format!("Recrute {name}"));
    // Signed, it keeps its name.
    let stage = stage_name(&screen.state.fighters[1].name);
    assert!(signed.starts_with(&format!("{stage} (")), "{signed}");
}

#[test]
fn the_market_tells_moves_offers_and_what_is_seen() {
    // A game whose fighter lives through the opening melee, to be sold, and the
    // wanted rival fighter too.
    let mut screen = screen(1);
    let data = Rc::clone(&screen.data);
    let target = RivalId {
        club: 2,
        fighter: 3,
    };
    let state = &screen.state;
    let wanted = state.rival_fighter(target).unwrap();
    let class = class_name(wanted, &data);
    let owner = club_name(2, state);
    let shown = stage_name(&wanted.name);
    assert_eq!(
        move_text(Move::Offer(target, 100), state, &data),
        format!("Offrir 100 pour {shown} ({class}, {owner})")
    );
    // Two stats seen at first, the others hidden.
    let seen = range_texts(wanted, &Scouting::default(), &data);
    assert_eq!(seen.iter().filter(|r| *r == "?").count(), 5);
    // A low offer is refused, and the week tells it.
    screen.decisions.moves = vec![Move::Offer(target, 10), Move::List(0)];
    screen.next_week();
    let (_, overview) = screen.last_week.as_ref().unwrap();
    let refused = format!("{owner} refuse l'offre pour {shown} ({class}, {owner})");
    assert!(overview.contains(&refused), "{overview:?}");
    assert_eq!(screen.state.transfer_list, [0]);
    // Offers came for the listed fighter.
    let offer = screen.state.sale_offers[0];
    let club = club_name(offer.rival, &screen.state);
    let name = fighter_name(0, &screen.state.fighters[0], &data);
    assert!(alert_texts(&screen).contains(&format!(
        "{club} veut acheter {name} pour {} (à accepter au marché cette semaine)",
        offer.price
    )));
    screen.decisions.moves = vec![Move::AcceptOffer {
        fighter: 0,
        rival: offer.rival,
    }];
    let money = screen.state.money;
    screen.next_week();
    let (_, overview) = screen.last_week.as_ref().unwrap();
    let gain = i64::from(offer.price);
    assert_eq!(
        overview[0],
        format!("Argent {} (+{gain}) : vente +{gain}", money + gain)
    );
    assert_eq!(
        overview[1],
        format!("Vend {name} à {club} pour {}", offer.price)
    );
    assert_eq!(condition_text(&screen.state.fighters[0]), "vendu");
}

#[test]
fn each_week_is_saved_and_resumed_at_launch() {
    let data = Rc::new(DesignData::load().unwrap());
    let folder = std::env::temp_dir().join(format!("lanista-club-{}", std::process::id()));
    let mut screen = saved_screen(7, &data, &folder);
    assert!(resume(&data, &folder).is_none());
    screen.next_week();
    screen.next_week();
    let resumed = resume(&data, &folder).unwrap();
    assert_eq!(resumed.state, screen.state);
    assert_eq!(resumed.message.as_deref(), Some("Partie reprise"));
    // A manual save is written to its slot.
    screen.save_slot(0);
    let slot = saves::read(&folder, saves::SLOTS[0], &data).unwrap();
    assert_eq!(slot.as_ref(), Some(&screen.state));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn saving_over_a_game_waits_for_confirmation() {
    let data = Rc::new(DesignData::load().unwrap());
    let folder = std::env::temp_dir().join(format!("lanista-slots-{}", std::process::id()));
    let mut screen = saved_screen(7, &data, &folder);
    screen.next_week();
    // Saving to an empty slot loses nothing: it is done at once.
    screen.ask(1);
    assert_eq!(screen.confirm, None);
    let saved = screen.state.clone();
    assert_eq!(
        screen.slots,
        [
            Slot::Empty,
            Slot::Game(
                saved.week,
                saved.name.clone(),
                saved.wealth,
                saved.continent
            ),
            Slot::Empty
        ]
    );
    screen.next_week();
    // Saving over a slot waits for the player.
    screen.ask(1);
    assert_eq!(screen.confirm, Some(1));
    let slot = saves::read(&folder, saves::SLOTS[1], &data).unwrap();
    assert_eq!(slot, Some(saved));
    screen.save_slot(1);
    let slot = saves::read(&folder, saves::SLOTS[1], &data).unwrap();
    assert_eq!((slot.as_ref(), screen.confirm), (Some(&screen.state), None));
    std::fs::remove_dir_all(folder).unwrap();
}

/// The milestone of phase 4: a whole season with one club, saved and reloaded
/// halfway, plays on exactly as if it had never stopped.
#[test]
fn a_whole_season_is_played_saved_and_reloaded() {
    // A game whose fighter lives the whole season: most die before its end.
    const SEED: u64 = 2;
    let data = Rc::new(DesignData::load().unwrap());
    let folder = std::env::temp_dir().join(format!("lanista-season-{}", std::process::id()));
    let mut screen = saved_screen(SEED, &data, &folder);
    // Halfway, on a week the club fought, so that there is a fight to watch again.
    let mut half = 0;
    while half < u64::from(data.calendar.season_weeks() / 2) || screen.fights.is_empty() {
        assert!(
            half < u64::from(data.calendar.season_weeks()),
            "never fought"
        );
        screen.next_week();
        half += 1;
    }
    let mut reloaded = resume(&data, &folder).unwrap();
    // The journal comes back with the game: each fighter's weeks, the last week, and
    // its fights to watch again.
    assert_ne!(reloaded.histories[0], []);
    assert_eq!(reloaded.histories, screen.histories);
    assert_eq!(reloaded.last_week, screen.last_week);
    assert_eq!(reloaded.fights, screen.fights);
    let again = to_watch(&reloaded.fights, &reloaded.state, &data);
    assert_ne!(again, []);
    assert_eq!(again, to_watch(&screen.fights, &screen.state, &data));
    for _ in half..u64::from(data.calendar.season_weeks()) {
        screen.next_week();
        reloaded.next_week();
        assert_eq!(reloaded.fights, screen.fights);
    }
    assert_eq!(reloaded.state, screen.state);
    let next = screen.state.date(&data);
    assert_eq!((next.season, next.week), (2, 1));
    // The rival fighters who lived the whole season took a year.
    let start = GameState::new(SEED, &data);
    let survivors: Vec<_> = start
        .rivals
        .iter()
        .zip(&screen.state.rivals)
        .flat_map(|(a, b)| a.fighters.iter().zip(&b.fighters))
        .filter(|(_, b)| b.status == Status::Active)
        .collect();
    assert_ne!(survivors, []);
    assert!(survivors.iter().all(|(a, b)| b.age == a.age + 1));
    std::fs::remove_dir_all(folder).unwrap();
}

/// Phase 6 milestone: in the season's opening week, the club's three fighters fight
/// a melee of 20 in Arles and duels in Arles and Rome; the three fights are watched
/// together, each as the week played it, and the season goes on as without a screen.
#[test]
fn three_fights_are_watched_together_one_of_them_a_melee_of_twenty() {
    let data = Rc::new(DesignData::load().unwrap());
    let mut screen = screen(7);
    let mut rng = ChaCha8Rng::seed_from_u64(9);
    for _ in 0..2 {
        screen
            .state
            .fighters
            .push(CareerFighter::random(&mut rng, &data));
        screen.histories.push(Vec::new());
    }
    let mut headless = screen.state.clone();
    let plan = |activity| WeekPlan {
        activity,
        care: false,
        refused: Refused::NONE,
        loadout: 0,
        focus: None,
    };
    let opening = Decisions {
        plans: vec![
            plan(Activity::Melee(ColosseumId(0))),
            plan(Activity::Fight(ColosseumId(0))),
            plan(Activity::Fight(ColosseumId(1))),
        ],
        ..Decisions::default()
    };
    screen.decisions = opening.clone();
    screen.next_week();
    next_week(&mut headless, &opening, &data);
    assert_eq!(screen.state, headless);
    assert_eq!(screen.to_watch.len(), 3);
    let melee = &screen.to_watch[0];
    // Arles' entrants, past twenty, share melees of even sizes.
    assert!((11..=20).contains(&melee.arena.fighters.len()));
    assert_eq!(melee.cast.club, [screen.fights[0].fight.me]);
    let fights = std::mem::take(&mut screen.to_watch);
    let mut watching = CombatScreen::watch(Rc::clone(&data), fights, Bindings::new(Vec::new()));
    let mut frame = 0;
    while watching.running() {
        // Uneven frames, as on screen: how a fight is shown never changes it.
        watching.advance([1.0 / 60.0, 1.0 / 144.0, 0.05][frame % 3] * 1.5);
        frame += 1;
    }
    for (view, report) in watching.views().iter().zip(&screen.fights) {
        assert_eq!(Report::new(&view.arena), report.fight.report);
        assert_eq!(view.arena.tick, report.fight.ticks);
    }
    // The rest of the season, on screen and without one.
    for _ in 1..data.calendar.season_weeks() {
        let decisions = screen.decisions.clone();
        screen.next_week();
        next_week(&mut headless, &decisions, &data);
    }
    assert_eq!(screen.state, headless);
    assert!(screen.state.opens_season(&data));
}

#[test]
fn a_title_is_fought_at_night() {
    let mut screen = screen(2);
    let arles = ColosseumId(0);
    // The season opens with a melee, by day, in the wood of a small colosseum.
    screen.next_week();
    let day = screen.to_watch[0].cast.setting;
    assert!(!day.night && !day.stone);
    screen.state.colosseums[0].champion = Some(Contender::Club(0));
    screen.decisions.plans[0].activity = Activity::TitleFight(arles);
    screen.next_week();
    assert!(screen.fights[0].title);
    let night = screen.to_watch[0].cast.setting;
    assert!(night.night);
    assert_eq!((night.continent, night.stone), (day.continent, day.stone));
}

#[test]
fn titles_are_told_in_the_menu() {
    let mut screen = screen(7);
    screen.state.colosseums[1].champion = Some(Contender::Club(0));
    let name = fighter_name(0, &screen.state.fighters[0], &screen.data);
    assert_eq!(
        alert_texts(&screen),
        [format!(
            "{name} : titre de Rome à défendre d'ici la saison 1, semaine 11"
        )]
    );
    // The rival champions defend in week 11, without the player.
    let mut screen = self::screen(7);
    for _ in 0..11 {
        screen.next_week();
    }
    let titles = &screen.week_titles;
    let clubs = &screen.state.rivals;
    assert!(
        titles
            .iter()
            .any(|(_, article)| article.byline.as_ref().is_some_and(|b| {
                b.contains(" contre ")
                    && clubs
                        .iter()
                        .any(|c| b.contains(&format!(", {})", named_club(&c.name))))
            })),
        "{titles:?}"
    );
}

#[test]
fn the_rival_clubs_are_listed() {
    let screen = screen(7);
    let rows = screen.rival_rows();
    assert_eq!(rows.len(), screen.state.rivals.len());
    let cells: Vec<_> = rows[..3]
        .iter()
        .map(|r| {
            (
                r.name.as_str(),
                r.culture.as_str(),
                r.profile.as_str(),
                r.wealth.as_str(),
                r.fighters,
                r.relation.as_str(),
            )
        })
        .collect();
    assert_eq!(
        cells,
        [
            (
                "Ludus Flavius",
                "Rome",
                "prudent",
                "pauvre",
                10,
                "+0, neutre"
            ),
            (
                "Zourkhaneh d'Enkidu",
                "Asie de l'Ouest",
                "vétéran",
                "pauvre",
                10,
                "+0, neutre"
            ),
            (
                "Clan de Tashunka",
                "Tribus amérindiennes",
                "vétéran",
                "pauvre",
                10,
                "+0, neutre"
            ),
        ]
    );
}

#[test]
fn a_club_s_page_tells_why_its_relation_moved_newest_first() {
    let mut screen = screen(7);
    let victim = RivalId {
        club: 0,
        fighter: 2,
    };
    let relation = screen.state.relations.entry(0).or_default();
    relation.score = -25;
    relation.changes = vec![
        Change {
            week: 3,
            points: 5,
            why: Reason::Sold { fighter: 0 },
        },
        Change {
            week: 34,
            points: -30,
            why: Reason::Killed { fighter: 0, victim },
        },
    ];
    let fighter = fighter_name(0, &screen.state.fighters[0], &screen.data);
    let victim = rival_fighter_name(victim, &screen.state, &screen.data);
    assert_eq!(
        screen.relation_lines(0),
        [
            format!("-30 : {fighter} a tué {victim} (saison 2, semaine 4)"),
            format!("+5 : vous lui avez vendu {fighter} (saison 1, semaine 3)"),
        ]
    );
    assert_eq!(screen.rival_rows()[0].relation, "-25, tendu");
    assert_eq!(screen.relation_lines(1), Vec::<String>::new());
}

#[test]
fn the_world_s_news_are_told_by_week_newest_first() {
    let mut screen = screen(7);
    screen.state.news = vec![
        News {
            week: 30,
            what: WorldNews::Closed(1),
        },
        News {
            week: 31,
            what: WorldNews::Founded(0),
        },
        News {
            week: 31,
            what: WorldNews::Title(1, TitleNews::Vacated { to: None }),
        },
    ];
    let founded = "Un nouveau ludus ouvre ses portes : Ludus Flavius (Rome), en Europe";
    let vacated = "Le champion de Rome n'est plus, son trône reste vide";
    let closed =
        "Faillite : Zourkhaneh d'Enkidu ferme ses portes, ses combattants partent au marché";
    assert_eq!(
        headlines(&screen),
        [
            (31, vec![vacated.to_owned(), founded.to_owned()]),
            (30, vec![closed.to_owned()]),
        ]
    );
    // The week just played leaves its titles to the week's title fights.
    screen.last_week = Some((31, Vec::new()));
    assert_eq!(headlines(&screen)[0], (31, vec![founded.to_owned()]));
}

/// Each week of the world's news with its headlines.
fn alert_texts(screen: &ClubScreen) -> Vec<String> {
    screen.alerts().into_iter().map(|(text, _)| text).collect()
}

fn headlines(screen: &ClubScreen) -> Vec<(u64, Vec<String>)> {
    let pages = screen.news_pages().into_iter();
    pages
        .map(|(week, articles)| (week, articles.into_iter().map(|a| a.headline).collect()))
        .collect()
}

#[test]
fn a_declared_rivalry_is_told_and_alerted() {
    let mut screen = screen(7);
    screen.state.relations.entry(1).or_default().rival_since = Some(4);
    screen.state.news = vec![News {
        week: 4,
        what: WorldNews::Rivalry(1, true),
    }];
    assert_eq!(
        headlines(&screen),
        [(
            4,
            vec!["Zourkhaneh d'Enkidu se déclare votre rival : vos combats contre lui attireront les foules".to_owned()]
        )]
    );
    assert!(alert_texts(&screen).contains(
        &"Zourkhaneh d'Enkidu est votre rival depuis la saison 1, semaine 4 : recettes à 150 %, renommée +3 par combat"
            .to_owned()
    ));
    assert_eq!(screen.rival_rows()[1].standing, Standing::Rival);
}

/// Phase 6 bis milestone: over three seasons on screen, a player who fills the club
/// and challenges, week after week, the club it gets along with least makes it a
/// declared rival, whose page tells the fights that did it; meanwhile a club closes
/// and another is founded, and every club's relation tells its reasons.
#[test]
fn three_seasons_where_a_club_becomes_a_rival_one_closes_and_one_is_founded() {
    let data = Rc::new(DesignData::load().unwrap());
    // Not every seed makes a rival, closes a club and founds one within three seasons.
    let mut screen = screen(10);
    let mut rivalry = None;
    let (mut closed, mut founded) = (false, false);
    for _ in 0..3 * u64::from(data.calendar.season_weeks()) {
        let state = &screen.state;
        if state.can_hire(&data)
            && let Some(a) = state
                .free_agents
                .iter()
                .position(|f| f.status == Status::Active)
        {
            let terms = GameState::asked_terms(&state.free_agents[a], &data);
            screen.decisions.moves.push(Move::Sign(a, terms));
        }
        // A rival fighter meets only one of the club's fighters in a challenge.
        let mut taken = Vec::new();
        for (i, plan) in screen.decisions.plans.iter_mut().enumerate() {
            let Activity::Fight(id) = plan.activity else {
                continue;
            };
            let open = (0..state.rivals.len()).filter(|&c| state.rivals[c].is_open());
            let target = open
                .flat_map(|club| {
                    let fighters = 0..state.rivals[club].fighters.len();
                    fighters.map(move |fighter| RivalId { club, fighter })
                })
                .filter(|rival| !taken.contains(rival))
                .filter(|&rival| state.may_challenge(i, id, rival, &data))
                .min_by_key(|rival| (state.relation(rival.club), rival.club));
            if let Some(rival) = target {
                plan.activity = Activity::Challenge(id, rival);
                taken.push(rival);
            }
        }
        screen.next_week();
        let week = screen.state.week - 1;
        for news in screen.state.news.iter().filter(|n| n.week == week) {
            match news.what {
                WorldNews::Rivalry(club, true) if rivalry.is_none() => {
                    rivalry = Some((club, screen.relation_lines(club)));
                }
                WorldNews::Closed(_) => closed = true,
                WorldNews::Founded(_) => founded = true,
                _ => {}
            }
        }
    }
    // The rival club's page, the week it declared itself, tells the fights between
    // the two clubs that brought it there.
    let (club, lines) = rivalry.unwrap();
    assert_ne!(lines, Vec::<String>::new());
    let changes = &screen.state.relations[&club].changes;
    assert!(changes.iter().all(|c| match c.why {
        Reason::Killed { victim: r, .. }
        | Reason::Beaten { rival: r, .. }
        | Reason::PactKept { rival: r, .. }
        | Reason::Betrayed { rival: r, .. } => r.club == club,
        _ => true,
    }));
    assert!(
        lines
            .iter()
            .any(|l| l.contains(" a battu ") || l.contains(" a tué ")),
        "{lines:?}"
    );
    assert!(closed && founded, "closed {closed} founded {founded}");
    // Every relation away from neutral tells why.
    for (&club, relation) in &screen.state.relations {
        assert!(relation.score == 0 || !screen.relation_lines(club).is_empty());
    }
}

#[test]
fn a_fighter_who_just_joined_tells_when_it_may_be_sold() {
    let mut screen = screen(7);
    let (state, data) = (&mut screen.state, &screen.data);
    assert_eq!(unsellable_text(&state.fighters[0], state, data), None);
    state.fighters[0].joined = Some(1);
    assert_eq!(
        unsellable_text(&state.fighters[0], state, data).unwrap(),
        "Arrivé récemment : vendable à partir de la saison 1, semaine 16"
    );
}

#[test]
fn a_rival_club_s_staff_is_told() {
    let data = DesignData::load().unwrap();
    assert_eq!(staff_text(&Staff::default()), "Personnel : aucun");
    let staff = Staff::of_levels(
        &[(Role::Trainer, 5), (Role::Doctor, 2)],
        &data.economy.staff,
    );
    assert_eq!(
        staff_text(&staff),
        "Personnel : entraîneur de niveau 5, médecin de niveau 2"
    );
}

#[test]
fn a_rival_fighter_s_standing_and_titles_are_told() {
    let screen = screen(7);
    let rosters = screen.state.rosters();
    let first = *screen.state.colosseums[0]
        .active_ranking(rosters)
        .next()
        .unwrap();
    let elo = first.elo;
    assert!(
        screen.standings(first.contender)[0].ends_with(&format!("1er, Elo {elo}")),
        "{:?}",
        screen.standings(first.contender)
    );
    let Some(Contender::Rival(champion)) = screen.state.colosseums[0].champion else {
        panic!("no rival champion in Arles");
    };
    let name = rival_fighter_name(champion, &screen.state, &screen.data);
    assert!(
        screen
            .titles_of(champion.club)
            .contains(&format!("Champion d'Arles : {name}"))
    );
    assert!(screen.standings(Contender::Rival(champion))[0].starts_with("champion, "));
    // Gone fighters are no longer ranked.
    let gone = RivalId {
        club: 0,
        fighter: 999,
    };
    let standings = screen.standings(Contender::Rival(gone));
    assert_eq!(standings.len(), screen.state.colosseums.len());
    assert!(standings.iter().all(|s| s == "non classé"));
}

#[test]
fn a_colosseum_s_honours_tell_each_reign() {
    let mut screen = screen(7);
    let reign = screen.state.colosseums[0].reigns[0];
    let Contender::Rival(id) = reign.holder else {
        panic!("no rival champion in Arles");
    };
    let club = rival_club_name(id.club, &screen.state);
    let from = date_in_sentence(reign.from, &screen.data);
    assert_eq!(
        reign_text(&reign, &screen.state, &screen.data),
        format!("pour {club}, de la {from} à aujourd'hui, aucune défense")
    );
    // The champion died with the title after two defenses.
    screen.state.rivals[id.club].fighters[id.fighter].status = Status::Dead;
    let died = Reign {
        defenses: 2,
        end: Some(ReignEnd {
            week: reign.from + 3,
            how: TitleLoss::Vacated,
        }),
        ..reign
    };
    let until = date_in_sentence(reign.from + 3, &screen.data);
    assert_eq!(
        reign_text(&died, &screen.state, &screen.data),
        format!("pour {club}, de la {from} à la {until}, 2 défenses, mort avec le titre")
    );
}

#[test]
fn the_page_of_a_fighter_gone_elsewhere_is_where_it_went() {
    let mut screen = screen(7);
    let id = RivalId {
        club: 1,
        fighter: 0,
    };
    let gone = &mut screen.state.rivals[1].fighters[0];
    gone.status = Status::Released;
    *gone = gone.moved(Contender::FreeAgent(0));
    screen.go_to(View::Outside(Target::Rival(id)));
    assert_eq!(screen.view, View::Outside(Target::FreeAgent(0)));
}

#[test]
fn a_club_without_fighter_plays_no_week_unless_it_buys_one() {
    let mut screen = screen(7);
    assert!(screen.can_play());
    for f in &mut screen.state.fighters {
        f.status = Status::Released;
    }
    assert!(!screen.can_play());
    let id = RivalId {
        club: 1,
        fighter: 0,
    };
    screen.decisions.moves.push(Move::Offer(id, 100));
    assert!(screen.can_play());
}

#[test]
fn a_starter_s_whole_sheet_opens_and_the_one_picked_there_joins_the_club() {
    let data = Rc::new(DesignData::load().unwrap());
    let found = GameState::found(
        7,
        (lanista_core::economy::Wealth::Modest, Continent::Asia),
        None,
        &data,
    );
    let mut screen = ClubScreen::new(data, found, None, Bindings::new(Vec::new()));
    let a = screen.state.starters[1];
    screen.go_to(View::Outside(Target::FreeAgent(a)));
    let ui = egui::Context::default();
    let _ = ui.run(egui::RawInput::default(), |ui| {
        let target = Target::FreeAgent(a);
        egui::CentralPanel::default().show(ui, |ui| screen.outside(ui, target));
    });
    screen.pick_starter(a);
    assert_eq!(screen.view, View::Sheet(0));
    assert_eq!(screen.state.fighters.len(), 1);
    assert_eq!(screen.state.starters, Vec::<usize>::new());
}

#[test]
fn pages_out_of_the_club_open_and_come_back() {
    let mut screen = screen(7);
    screen.view = View::Colosseums;
    let id = RivalId {
        club: 1,
        fighter: 0,
    };
    screen.go_to(View::Outside(Target::Rival(id)));
    screen.go_to(View::Rival(1));
    // « Retour » goes back page by page, to the colosseums, then no further.
    screen.back();
    assert_eq!(screen.view, View::Outside(Target::Rival(id)));
    screen.back();
    screen.back();
    assert_eq!(screen.view, View::Colosseums);
    // « Suivant » opens them again, until another view is opened.
    screen.next();
    assert_eq!(screen.view, View::Outside(Target::Rival(id)));
    screen.go_to(View::Staff);
    screen.next();
    assert_eq!(screen.view, View::Staff);
    // A free agent's sheet does not outlive the week: the list changes.
    screen.view = View::Market;
    screen.go_to(View::Outside(Target::FreeAgent(0)));
    screen.decisions.plans[0].activity = Activity::Rest;
    screen.next_week();
    assert_eq!(screen.view, View::Market);
    let mut f = screen.state.free_agents[0].clone();
    assert_eq!(market::observed_text(&f), "Jamais observé");
    f.observed_weeks = 2;
    assert_eq!(market::observed_text(&f), "Observé 2 semaines");
}

#[test]
fn the_recap_sets_the_ranking_after_the_week_against_the_one_before() {
    let mut screen = screen(7);
    // Past the season's opening and its melees.
    screen.state.week = 2;
    let rome = ColosseumId(1);
    screen.decisions.plans[0].activity = Activity::Fight(rome);
    screen.next_week();
    let summary = &screen.state.journal.last.as_ref().unwrap().summary;
    let [(id, before)] = summary.rankings_before.as_slice() else {
        panic!("{:?}", summary.rankings_before);
    };
    let rows = colosseums::recap_rows(*id, before, &screen.state, &screen.data);
    let ours = rows
        .iter()
        .find(|r| r.contender == Contender::Club(0))
        .expect("the club's fighter in the recap");
    let fight = &screen.fights[0].fight;
    assert_eq!(ours.won > 0, fight.result == FightResult::Won);
    // The first ranks, then the club's fighter and those around it.
    assert_eq!(rows[0].rank, 0);
    assert!(rows.windows(2).all(|w| w[0].rank < w[1].rank));
    assert!(
        rows.iter()
            .all(|r| r.gap == (r.rank > 0 && rows.iter().all(|o| o.rank != r.rank - 1)))
    );
    // One signed during the week was a free agent before it: not new to the ranking.
    let signed = rows
        .iter()
        .find(|r| r.contender != Contender::Club(0))
        .unwrap();
    screen.state.free_agents[0].moved_to = Some(signed.contender);
    let mut before = before.clone();
    for r in before
        .iter_mut()
        .filter(|r| r.contender == signed.contender)
    {
        r.contender = Contender::FreeAgent(0);
    }
    let again = colosseums::recap_rows(*id, &before, &screen.state, &screen.data);
    let row = again.iter().find(|r| r.contender == signed.contender);
    assert_eq!(row, Some(signed));
}

#[test]
fn the_newspaper_opens_on_the_last_week_played() {
    let mut screen = screen(7);
    assert_eq!(screen.issues(), Vec::<u64>::new());
    for _ in 0..3 {
        screen.next_week();
    }
    let issues = screen.issues();
    assert_eq!(issues.first(), Some(&3));
    // Newest first, each week once.
    assert!(issues.windows(2).all(|w| w[0] > w[1]));
    screen.shown_issue = issues.last().copied();
    screen.next_week();
    assert_eq!(screen.shown_issue, None);
}

#[test]
fn the_market_filters_by_age_fame_and_record() {
    let screen = screen(7);
    let mut f = screen.state.free_agents[0].clone();
    f.age = 25;
    f.record = lanista_core::fighter::career::Record {
        wins: 3,
        losses: 1,
        draws: 0,
    };
    let filter_shows = |filter: MarketFilter, f: &CareerFighter| filter.shows(f);
    let shows = |filter: MarketFilter| filter.shows(&f);
    assert!(shows(MarketFilter::default()));
    assert!(!shows(MarketFilter::new((26, 99), 0, 0, 0)));
    assert!(!shows(MarketFilter::new((0, 24), 0, 0, 0)));
    assert!(!shows(MarketFilter::new((0, 99), f.fame.value() + 1, 0, 0)));
    assert!(shows(MarketFilter::new((25, 25), 0, 3, 75)));
    assert!(!shows(MarketFilter::new((0, 99), 0, 4, 0)));
    assert!(!shows(MarketFilter::new((0, 99), 0, 0, 76)));
    let mut other = MarketFilter::default();
    other.class = Some(lanista_core::fighter::ClassId(f.class.0 + 1));
    assert!(!shows(other));
    other.class = Some(f.class);
    assert!(shows(other));
    f.observed_weeks = 0;
    other.seen = true;
    assert!(!filter_shows(other, &f));
    f.observed_weeks = 1;
    assert!(filter_shows(other, &f));
}

#[test]
fn the_market_sorts_by_the_column_clicked() {
    let screen = screen(7);
    let data = &screen.data;
    let ages = |sort: MarketSort| {
        let mut rows: Vec<_> = screen.state.free_agents.iter().collect();
        sort.apply(&mut rows, |f| f, data);
        rows.iter().map(|f| f.age).collect::<Vec<_>>()
    };
    let down = ages(MarketSort::new(SortBy::Age, false));
    assert!(down.is_sorted_by(|a, b| a >= b), "{down:?}");
    let up = ages(MarketSort::new(SortBy::Age, true));
    assert!(up.is_sorted(), "{up:?}");
    assert_ne!(up.first(), up.last(), "the free agents are all of one age");
}

#[test]
fn a_week_the_money_cannot_pay_for_is_an_alert() {
    let mut screen = screen(7);
    assert!(screen.unpaid().iter().all(|&u| !u));
    screen.decisions.plans[0].activity = Activity::Train;
    screen.state.money = 0;
    let name = fighter_name(0, &screen.state.fighters[0], &screen.data);
    let alert = format!("{name} : pas assez d'argent pour sa semaine");
    assert!(alert_texts(&screen).contains(&alert));
    assert_eq!(screen.alerts()[0].1, View::Sheet(0));
}

#[test]
fn a_title_let_go_is_an_alert() {
    let mut screen = screen(7);
    screen.state.colosseums[1].champion = Some(Contender::Club(0));
    let name = fighter_name(0, &screen.state.fighters[0], &screen.data);
    let gives_up = |screen: &ClubScreen| {
        alert_texts(screen)
            .iter()
            .any(|a| a.starts_with(&format!("{name} renonce au titre")))
    };
    assert!(!gives_up(&screen));
    screen.decisions.orders[0].forfeit = true;
    assert!(gives_up(&screen));
}

#[test]
fn alerts_tell_where_a_fighter_is_hurt() {
    let mut screen = screen(7);
    screen.state.fighters[0].injuries.push(Injury {
        location: lanista_core::fighter::injury::Location::Arm(Side::Right),
        severity: Severity::Medium,
        weeks_left: 3,
    });
    let hand = screen.state.fighters[0].dominant_hand;
    let arm = injury_text(screen.state.fighters[0].injuries[0], hand);
    assert_eq!(
        alert_texts(&screen),
        [format!(
            "{} : blessure, {arm}",
            fighter_name(0, &screen.state.fighters[0], &screen.data)
        )]
    );
    assert!(arm.starts_with("Bras droit"), "{arm}");
    // The alert leads to the fighter's sheet.
    assert_eq!(screen.alerts()[0].1, View::Sheet(0));
}

#[test]
fn a_hurt_fighter_who_fights_or_an_ending_contract_holds_the_week_back() {
    let mut screen = screen(7);
    assert_eq!(screen.blockers(), []);
    screen.state.fighters[0].injuries.push(Injury {
        location: lanista_core::fighter::injury::Location::Arm(Side::Right),
        severity: Severity::Medium,
        weeks_left: 3,
    });
    screen.decisions.plans[0].activity = Activity::Fight(ColosseumId(0));
    assert_eq!(screen.blockers()[0].1, View::Sheet(0));
    screen.decisions.plans[0].activity = Activity::Rest;
    assert_eq!(screen.blockers(), []);
    // The off-season's first week: contracts in their last season end with it.
    let calendar = &screen.data.calendar;
    screen.state.week = u64::from(calendar.competition_weeks + calendar.great_event_weeks + 1);
    screen.state.fighters[0].contract.as_mut().unwrap().ends = 1;
    assert_eq!(screen.blockers()[0].1, View::Market);
    let terms = GameState::asked_terms(&screen.state.fighters[0], &screen.data);
    screen.decisions.moves.push(Move::Renew(0, terms));
    assert_eq!(screen.blockers(), []);
}

#[test]
fn the_same_plan_as_last_week_is_had_again() {
    let mut screen = screen(7);
    screen.decisions.plans[0].activity = Activity::Rest;
    screen.next_week();
    assert_ne!(screen.decisions.plans[0].activity, Activity::Rest);
    screen.repeat_last_week();
    assert_eq!(screen.decisions.plans[0].activity, Activity::Rest);
}

#[test]
fn an_alert_tells_a_construction_is_finished() {
    let mut screen = screen(7);
    let site = lanista_core::ludus::Site {
        building: 0,
        weeks_left: 1,
    };
    let start = usize::try_from(screen.data.ludus.start).unwrap();
    screen.state.ludus.plots[start] = Some(site);
    screen.next_week();
    let name = building_name(0, &screen.data);
    let built = (
        format!("Fin des travaux sur le terrain {} : {name}", start + 1),
        View::Ludus,
    );
    assert!(screen.alerts().contains(&built), "{:?}", screen.alerts());
    screen.next_week();
    assert!(!screen.alerts().contains(&built));
}

/// Every view drawn once, headless, on a screen wide enough for three cards a row,
/// in a world a few weeks on: none panics.
#[test]
fn every_view_is_drawn() {
    // A game whose fighter lives through its first weeks.
    let mut screen = screen(2);
    for _ in 0..12 {
        screen.next_week();
    }
    screen.to_watch.clear();
    let ui = egui::Context::default();
    crate::theme::apply(&ui);
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 900.0),
        )),
        ..Default::default()
    };
    let draw = |screen: &mut ClubScreen| {
        let _ = ui.run(input(), |ui| {
            let _ = screen.panels(ui);
        });
    };
    let views = [
        View::Menu,
        View::Roster,
        View::Sheet(0),
        View::Fights,
        View::Paper,
        View::Colosseums,
        View::Market,
        View::Rival(0),
        View::Map,
    ];
    let pages = wiki::Entry::CATEGORIES
        .into_iter()
        .chain(wiki::entries(&screen.data));
    let views: Vec<View> = views.into_iter().chain(pages.map(View::Wiki)).collect();
    for view in views {
        screen.view = view;
        draw(&mut screen);
    }
    // The market's card, in each tab.
    screen.view = View::Market;
    let rival = RivalId {
        club: 0,
        fighter: 0,
    };
    for (tab, shown) in [
        (MarketTab::FreeAgents, Contender::FreeAgent(0)),
        (MarketTab::Rivals, Contender::Rival(rival)),
        (MarketTab::Yours, Contender::Club(0)),
    ] {
        screen.market_tab = tab;
        screen.market_shown = Some(shown);
        draw(&mut screen);
    }
    screen.view = View::Staff;
    for role in Role::ALL {
        screen.shown_role = role;
        draw(&mut screen);
    }
    // The ludus: a free plot's catalog, a building decided, a plot past the last.
    screen.view = View::Ludus;
    draw(&mut screen);
    screen.state.money = 100_000;
    screen.decisions.ludus = vec![
        lanista_core::ludus::LudusMove::Build {
            plot: 4,
            building: 0,
        },
        lanista_core::ludus::LudusMove::BuyParcel(3),
    ];
    for plot in [0, 99] {
        screen.shown_plot = Some(plot);
        draw(&mut screen);
    }
    assert!(
        screen
            .pending_lines()
            .iter()
            .any(|l| l.contains("Terrain d'entraînement"))
    );
    // Named after the club's culture.
    screen.state.culture = "grece".into();
    assert_eq!(school_name(&screen.state, &screen.data), "Palestre");
    screen.state.culture = String::new();
    assert_eq!(school_name(&screen.state, &screen.data), "Ludus");
    // A fight on the sheet shows its likely opponent.
    screen.decisions.plans[0].activity = Activity::Fight(ColosseumId(0));
    screen.view = View::Sheet(0);
    draw(&mut screen);
    let likely = screen.likely.as_ref().and_then(|(_, l)| l.as_ref());
    assert!(likely.is_some_and(|(_, l)| !l.is_empty()));
}

/// Text on the newspaper's page is in ink, the strong one included.
#[test]
fn the_newspaper_is_written_in_ink() {
    let ui = egui::Context::default();
    crate::theme::apply(&ui);
    let _ = ui.run(egui::RawInput::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            paper::parchment(ui, |ui| {
                assert_eq!(ui.visuals().strong_text_color(), crate::theme::INK);
                assert_eq!(ui.visuals().text_color(), crate::theme::INK);
            });
        });
    });
}

/// The week column of a fighter's page keeps to its width, whatever the week, the
/// language and the size of the text.
#[test]
fn the_week_column_keeps_to_its_width() {
    let mut screen = screen(2);
    screen.next_week();
    let data = Rc::clone(&screen.data);
    for (language, text) in [("fr", 100), ("en", 100), ("fr", 150), ("en", 150)] {
        assert!(crate::lang::set_language(language));
        let ui = egui::Context::default();
        crate::theme::apply(&ui);
        crate::theme::set_text_size(&ui, text);
        for activity in [
            Activity::Rest,
            Activity::Train,
            Activity::Fight(ColosseumId(0)),
            Activity::Travel(Continent::Asia),
        ] {
            screen.decisions.plans[0].activity = activity;
            let mut width = 0.0;
            let _ = ui.run(egui::RawInput::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let size = egui::vec2(fighter_sheet::WEEK_WIDTH, 800.0);
                    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                    let mut column = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    let week = SheetWeek {
                        i: 0,
                        plan: screen.decisions.plans.get_mut(0),
                        orders: screen.decisions.orders.get_mut(0),
                        special: &[],
                        likely: &mut screen.likely,
                    };
                    let f = &screen.state.fighters[0];
                    week_panel(&mut column, f, week, None, &screen.state, &data);
                    width = column.min_rect().width();
                });
            });
            assert!(
                width <= fighter_sheet::WEEK_WIDTH + 0.5,
                "{language}, {text} %, {activity:?}: {width}"
            );
        }
    }
    assert!(crate::lang::set_language("fr"));
}
