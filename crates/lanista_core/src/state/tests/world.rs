//! The world as a whole: the ledger, determinism and seasons without the player.

use super::*;

#[test]
fn money_moves_only_through_the_ledger() {
    let data = data();
    let mut state = game(3, &data);
    for _ in 0..60 {
        let before = state.money;
        let decisions = state.suggested_decisions(&data);
        let summary = next_week(&mut state, &decisions, &data);
        let total: i64 = summary.ledger.iter().map(|t| t.amount).sum();
        assert_eq!(state.money, before + total);
    }
}

#[test]
fn same_seed_same_decisions_same_game() {
    let game = || {
        let data = data();
        let mut state = game(9, &data);
        for _ in 0..20 {
            let decisions = state.suggested_decisions(&data);
            next_week(&mut state, &decisions, &data);
        }
        state
    };
    assert_eq!(game(), game());
}

#[test]
fn rival_clubs_play_their_weeks_without_the_player() {
    let data = data();
    let mut state = game(5, &data);
    state.fighters[0].status = Status::Retired;
    let start = state.clone();
    for _ in 0..60 {
        next_week(&mut state, &Decisions::default(), &data);
    }
    for (c, colosseum) in state.colosseums.iter().enumerate() {
        let elos: Vec<i32> = colosseum.ranking.iter().map(|r| r.elo).collect();
        assert!(
            elos.iter().any(|&e| e > data.world.elo_start + 50),
            "{c}: {elos:?}"
        );
        // Those who lose often die before they sink far: a bit below the start.
        assert!(
            elos.iter().any(|&e| e < data.world.elo_start - 25),
            "{c}: {elos:?}"
        );
    }
    let wanted = usize::try_from(data.world.roster.wanted).unwrap();
    for (rival, before) in state.rivals.iter().zip(&start.rivals) {
        // They tire, get hurt, die or retire, and the club signs free agents.
        assert!(rival.fighters.len() > before.fighters.len());
        assert!(rival.active() >= wanted);
        assert!(rival.fighters.iter().any(|f| f.form.value() < 100));
        assert_ne!(rival.money, before.money);
    }
}

/// The clubs founded in the last `weeks` weeks, by the news.
fn founded_within(state: &GameState, weeks: u64) -> Vec<usize> {
    (state.news.iter())
        .filter_map(|n| match n.what {
            WorldNews::Founded(club) if n.week + weeks > state.week => Some(club),
            _ => None,
        })
        .collect()
}

/// Whether rival club `club` has someone on its staff, or could hire no one on the
/// staff market as it is.
fn staffed(state: &GameState, club: usize, data: &DesignData) -> bool {
    let rival = &state.rivals[club];
    let staff = &rival.staff;
    let shares = i64::from(data.economy.staff.salary_shares(rival.active()));
    let rules = (rival.rules(data), rivals::staff_posts(rival.wealth));
    let money = rival.money / shares;
    staff.trainer.is_some()
        || staff.doctor.is_some()
        || staff.recruiter.is_some()
        || rivals::staff_moves(staff, money, rules, &state.staff_market).is_empty()
}

/// Every fighter in activity wears its club's colour, or none on the market, and no open
/// rival club has the player's.
fn assert_colours_worn(state: &GameState, week: u64) {
    let wear = |fighters: &[CareerFighter], colour: u32| {
        for f in fighters.iter().filter(|f| f.status == Status::Active) {
            let Appearance::Layered { tunic, .. } = f.appearance else {
                continue;
            };
            assert_eq!(tunic, colour, "week {week}: {:?}", f.name);
        }
    };
    wear(&state.fighters, state.tunic);
    wear(&state.free_agents, UNDYED);
    for rival in &state.rivals {
        wear(&rival.fighters, rival.tunic);
        assert_ne!(rival.tunic, state.tunic);
        assert_ne!(rival.tunic, UNDYED);
    }
}

/// Every fighter in activity has a name, and no two share it.
fn assert_names_apart(state: &GameState, week: u64) {
    let rivals = state.rivals.iter().flat_map(|r| &r.fighters);
    let mut names: Vec<_> = state
        .fighters
        .iter()
        .chain(rivals)
        .chain(&state.free_agents)
        .filter(|f| f.status == Status::Active && f.moved_to.is_none())
        .map(|f| &f.name)
        .collect();
    assert!(names.iter().all(|n| !n.is_empty()), "week {week}");
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count, "week {week}");
}

/// The milestone of phase 5: seasons follow one another where rankings, champions and
/// markets change without the player.
#[test]
fn everyone_fights_at_most_once_a_week() {
    let data = DesignData::load().unwrap();
    let mut state = GameState::new(1, &data);
    // Each fighter's fights so far, by id; one who moved counts where it is active.
    let fights = |s: &GameState| {
        let mut fights = std::collections::BTreeMap::new();
        let rivals = s.rivals.iter().flat_map(|r| &r.fighters);
        for f in rivals.chain(&s.free_agents).chain(&s.fighters) {
            if f.status == Status::Active || !fights.contains_key(&f.id) {
                fights.insert(f.id, f.record.wins + f.record.losses + f.record.draws);
            }
        }
        fights
    };
    // Outsider title defenses come every few weeks: a season holds many.
    for week in 1..=u64::from(data.calendar.season_weeks()) {
        let before = fights(&state);
        let decisions = state.suggested_decisions(&data);
        next_week(&mut state, &decisions, &data);
        for (id, n) in fights(&state) {
            let had = before.get(&id).copied().unwrap_or(n);
            assert!(n <= had + 1, "week {week}: fighter {id} fought {}", n - had);
        }
    }
}

/// Phase 7 bis's milestone.
#[test]
fn three_seasons_where_the_player_builds_a_renowned_school_and_loses_it_while_rivals_build() {
    let data = DesignData::load().unwrap();
    let mut state = GameState::new(8, &data);
    state.money = 100_000;
    // No club stays rich three seasons long (see the phase 5 milestone): one is made
    // so, with money to build.
    state.rivals[0].wealth = Wealth::Rich;
    state.rivals[0].money = 30_000;
    let rules = &data.ludus;
    let key = |k: &str| rules.buildings.iter().position(|b| b.key == k).unwrap();
    let family = |b: usize| rules.buildings[b].family.as_str();
    let (field, school) = (key("terrain_entrainement"), key("ecole_recrues"));
    let start = usize::try_from(rules.start).unwrap();
    let season = u64::from(data.calendar.season_weeks());
    let mut renowned = None;
    let mut told = Vec::new();
    for week in 1..=3 * season {
        let mut decisions = state.suggested_decisions(&data);
        decisions.ludus = match week {
            // Three plots of training: two fields and a school for rookies.
            1 => vec![
                LudusMove::BuyParcel(start - 1),
                LudusMove::BuyParcel(start + 1),
                LudusMove::Build {
                    plot: start,
                    building: field,
                },
                LudusMove::Build {
                    plot: start - 1,
                    building: school,
                },
                LudusMove::Build {
                    plot: start + 1,
                    building: field,
                },
            ],
            // A season and a half later, a field torn down.
            w if w == season * 3 / 2 => vec![LudusMove::Demolish(start + 1)],
            _ => Vec::new(),
        };
        next_week(&mut state, &decisions, &data);
        for n in state.news.iter().filter(|n| n.week == state.week - 1) {
            if let WorldNews::Specialty(club, f) = n.what {
                told.push((club, f));
            }
        }
        let titled = state.ludus.titles(rules).count() > 0;
        if titled && renowned.is_none() {
            renowned = Some(week);
        }
        if week < season * 3 / 2 && renowned.is_some() {
            assert!(titled, "week {week}");
            // Young fighters sign for less, older ones as usual.
            let mut f = state.free_agents[0].clone();
            f.age = rules.youth_age;
            assert!(state.wage_off(&f, &data) > 0);
            f.age += 1;
            assert_eq!(state.wage_off(&f, &data), 0);
        }
    }
    // The title came once the buildings stood, and the Acta Diurna told it.
    let won = renowned.unwrap();
    assert!(won <= 5, "{won}");
    assert!(told.contains(&(Club::Player, 0)), "{told:?}");
    // Lost with a field.
    assert_eq!(state.ludus.titles(rules).count(), 0);
    let mut young = state.free_agents[0].clone();
    young.age = rules.youth_age;
    assert_eq!(state.wage_off(&young, &data), 0);
    // The rival clubs built by their wealth: training for the poor, care for the rich.
    let built =
        |r: &Rival| -> Vec<usize> { r.ludus.plots.iter().flatten().map(|s| s.building).collect() };
    let open = || state.rivals.iter().filter(|r| r.is_open());
    assert!(open().any(|r| r.wealth == Wealth::Poor
        && !built(r).is_empty()
        && built(r).iter().all(|&b| family(b) == "entrainement")));
    // The rich one cared first, enough for the doctors' title, told by the news.
    let rich = built(&state.rivals[0]);
    let cares = rich.iter().filter(|&&b| family(b) == "soins").count();
    assert!(cares >= 3, "{rich:?}");
    assert!(told.contains(&(Club::Rival(0), 1)), "{told:?}");
}

#[test]
fn three_seasons_live_without_the_player() {
    let data = DesignData::load().unwrap();
    // About one world in ten sees no club closed in three seasons: not this one.
    let mut state = GameState::new(9, &data);
    state.fighters[0].status = Status::Retired;
    let start = state.clone();
    let season = u64::from(data.calendar.season_weeks());
    let wanted = usize::try_from(data.world.roster.wanted).unwrap();
    let mut title_changes = vec![0; state.colosseums.len()];
    let mut leaders = Vec::new();
    for week in 1..=3 * season {
        let summary = next_week(&mut state, &Decisions::default(), &data);
        for (c, news) in summary.titles {
            if !matches!(news, TitleNews::Fight { result, .. } if title_kept(result)) {
                title_changes[c] += 1;
            }
        }
        // A club that loses fighters after its signings (sold to another, killed in a
        // melee or a title defense, several in a hard week) recruits the next week; a
        // poor one may run into debt, and closes once ruined (`club_lives`).
        for rival in state.rivals.iter().filter(|r| r.is_open()) {
            assert!(
                rival.active() + 4 >= wanted,
                "week {week}: {:?}",
                rival.name
            );
        }
        assert_names_apart(&state, week);
        assert_colours_worn(&state, week);
        if week % season == 0 {
            let rosters = state.rosters();
            let firsts: Vec<Contender> = state
                .colosseums
                .iter()
                .map(|c| c.active_ranking(rosters).next().unwrap().contender)
                .collect();
            leaders.push(firsts);
        }
    }
    // Most titles changed hands (a great champion may keep one three seasons long),
    // and the first ranks are not those of the first season.
    let changed = title_changes.iter().filter(|&&n| n > 0).count();
    assert!(changed * 4 >= title_changes.len() * 3, "{title_changes:?}");
    assert_ne!(leaders[0], leaders[2], "{leaders:?}");
    // Ruined clubs closed, their fighters gone to the market, and new ones were
    // founded at the off-seasons, the last ones still in the news.
    let told = state.news.iter().map(|n| n.what);
    let closed: Vec<usize> = (0..state.rivals.len())
        .filter(|&k| !state.rivals[k].is_open())
        .collect();
    assert_ne!(closed, Vec::<usize>::new());
    assert!(closed.iter().all(|&k| state.rivals[k].active() == 0));
    assert!(state.rivals.len() > start.rivals.len());
    assert!(told.clone().any(|n| matches!(n, WorldNews::Founded(_))));
    // The clubs replaced those who died, retired or were released in the off-season.
    // Fighters released at `release_age` are worth signing, so the clubs seldom buy
    // from one another (none here).
    for (rival, before) in state.rivals.iter().zip(&start.rivals) {
        assert!(!rival.is_open() || rival.fighters.len() > before.fighters.len());
    }
    let released = state
        .rivals
        .iter()
        .flat_map(|r| &r.fighters)
        .filter(|f| f.status == Status::Released)
        .count();
    assert!(released > 0);
    // Three off-seasons of rookies, some signed by the clubs.
    let rookie_age = data.economy.market.rookie_age;
    let young = state
        .rivals
        .iter()
        .flat_map(|r| &r.fighters)
        .filter(|f| f.status == Status::Active && f.age <= rookie_age + 2)
        .count();
    assert!(young > 0);
    // The clubs hired among the candidates, a poor one its recruiter first (it may
    // not afford a trainer besides, nor find one when forty clubs share the
    // market); their salaries, paid for every three fighters, keep their money
    // within bounds (up to 26 000 without them).
    // A club founded at the last off-season may not have found one yet, and one
    // near ruin (ruined last season, or short of the candidates' pay) hires none.
    let founded = founded_within(&state, season);
    for (club, rival) in state.rivals.iter().enumerate().filter(|(_, r)| r.is_open()) {
        let spared = founded.contains(&club) || rival.ruined_seasons > 0;
        assert!(spared || staffed(&state, club, &data), "{:?}", rival.staff);
        assert!(rival.money < 25_000, "{}", rival.money);
    }
    assert!(
        state
            .rivals
            .iter()
            .any(|r| r.wealth == Wealth::Poor && r.staff.recruiter.is_some())
    );
    // Poor and modest clubs live side by side, each one's wealth following its money.
    // ponytail: no rich club left after three seasons since a fighter giving up must
    // reach the door, the dead cost too much to replace; rebalance the economy.
    let mut wealths: Vec<Wealth> = state.rivals.iter().map(|r| r.wealth).collect();
    wealths.sort();
    wealths.dedup();
    assert!(wealths.starts_with(&[Wealth::Poor, Wealth::Modest]));
    // Free agents fought too, ranked in the colosseum free to enter; some were
    // signed with their record, and some died in the arena.
    let fights = |f: &CareerFighter| f.record.wins + f.record.losses + f.record.draws;
    let agents = &state.free_agents;
    assert!(
        agents
            .iter()
            .any(|f| f.status == Status::Active && fights(f) > 0)
    );
    assert!(agents.iter().any(|f| {
        let signed = f.moved_to.and_then(|to| state.rosters().fighter(to));
        f.status == Status::Sold && signed.is_some_and(|s| fights(s) > 0)
    }));
    assert!(agents.iter().any(|f| f.status == Status::Dead));
    assert!(
        state.colosseums[0]
            .active_ranking(state.rosters())
            .any(|r| matches!(r.contender, Contender::FreeAgent(_)))
    );
    assert_eq!(state.date(&data).season, 4);
}

#[test]
fn rival_clubs_hire_the_candidates_their_money_can_keep_and_pay_them() {
    let data = data();
    let mut state = game(7, &data);
    state.fighters[0].status = Status::Retired;
    state.rivals[0].money = 100_000;
    state.rivals[1].money = 0;
    state.staff_market.clear();
    for (role, level) in [(Role::Trainer, 3), (Role::Trainer, 5), (Role::Doctor, 5)] {
        offered(&mut state, role, level, &data);
    }
    next_week(&mut state, &Decisions::default(), &data);
    let staff = &data.economy.staff;
    let best = Staff::of_levels(&[(Role::Trainer, 5), (Role::Doctor, 5)], staff);
    assert_eq!(state.rivals[0].staff, best);
    assert_eq!(state.rivals[1].staff, Staff::default());
    // The salaries are paid each week: broke, the club lets its staff go.
    let salaries: u32 = best.salaries().sum();
    state.rivals[0].money = i64::from(salaries) - 1;
    next_week(&mut state, &Decisions::default(), &data);
    assert_eq!(state.rivals[0].staff, Staff::default());
}

#[test]
fn free_agents_fight_where_entry_is_free_and_take_their_elo_to_the_club() {
    let data = data();
    let mut state = game(7, &data);
    state.fighters[0].status = Status::Retired;
    // Fit free agents register in Arles, free to enter, never in Rome.
    let plans = state.free_agent_plans(&data);
    assert!(
        plans
            .iter()
            .all(|p| matches!(p.activity, Activity::Rest | Activity::Fight(ColosseumId(0))))
    );
    assert!(
        plans
            .iter()
            .any(|p| p.activity == Activity::Fight(ColosseumId(0)))
    );
    assert!(plans.iter().all(|p| !p.care));
    let money: Vec<i64> = state.rivals.iter().map(|r| r.money).collect();
    while !state.colosseums[0]
        .ranking
        .iter()
        .any(|r| matches!(r.contender, Contender::FreeAgent(_)))
    {
        assert!(state.week < 10, "no free agent fought");
        next_week(&mut state, &Decisions::default(), &data);
    }
    assert_ne!(
        state.rivals.iter().map(|r| r.money).collect::<Vec<_>>(),
        money
    );
    let ranked = state.colosseums[0]
        .ranking
        .iter()
        .find_map(|r| match r.contender {
            Contender::FreeAgent(a) if state.free_agents[a].status == Status::Active => {
                Some((a, r.elo))
            }
            _ => None,
        });
    let (a, elo) = ranked.expect("a ranked free agent still on the market");
    // Its first fight may be the season-opening melee, a draw at the time limit.
    let record = state.free_agents[a].record;
    assert!(record.wins + record.losses + record.draws > 0);
    // Signed, it keeps its Elo, now the club's; released, it takes it back.
    state.fighters[0].status = Status::Active;
    let stay = Decisions {
        plans: vec![REST, REST],
        ..moves(&[sign(&state, a, &data)])
    };
    next_week(&mut state, &stay, &data);
    assert_eq!(state.free_agents[a].status, Status::Sold);
    let club = &state.colosseums[0];
    assert_eq!(club.elo(Contender::Club(1), &data.world), elo);
    assert!(
        !club
            .ranking
            .iter()
            .any(|r| r.contender == Contender::FreeAgent(a))
    );
    let release = Decisions {
        plans: vec![REST, REST],
        ..moves(&[Move::Release(1)])
    };
    // Back on the market before the free agents who arrive at the end of the week.
    let released = state.free_agents.len();
    next_week(&mut state, &release, &data);
    let back = Contender::FreeAgent(released);
    let rank = state.colosseums[0]
        .ranking
        .iter()
        .find(|r| r.contender == back);
    assert!(rank.is_some() || state.free_agents[released].status != Status::Active);
}

#[test]
fn rival_fighters_follow_their_clubs_rules_and_the_club_meets_those_registered() {
    let data = data();
    let mut state = game(3, &data);
    assert_eq!(state.rivals[0].profile, Profile::Cautious);
    assert_eq!(state.rivals[1].profile, Profile::Aggressive);
    state.rivals[0].fighters[0].form = crate::fighter::form::Form::new(50);
    state.rivals[1].fighters[0].form = crate::fighter::form::Form::new(50);
    let plans = state.rival_plans(&data);
    assert_eq!(plans[0][0].activity, Activity::Rest);
    assert!(matches!(plans[1][0].activity, Activity::Fight(_)));
    // Only one registered in Arles and not fought yet: the club meets it.
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let mut only = OutsiderPlans {
        rivals: state
            .rivals
            .iter()
            .map(|r| vec![REST; r.fighters.len()])
            .collect(),
        free_agents: vec![REST; state.free_agents.len()],
    };
    let arles = Activity::Fight(ColosseumId(0));
    let one = Contender::Rival(RivalId {
        club: 1,
        fighter: 0,
    });
    only.set_activity(one, arles);
    let mut fought = Vec::new();
    let world = (
        &state.colosseums[..],
        &state.rivals[..],
        &state.free_agents[..],
        &data.world,
    );
    let me = &state.fighters[0];
    let arles = (arles, 0, me);
    assert_eq!(
        opponent(&mut rng, world, arles, &only, &fought),
        Some((0, one))
    );
    let four = RivalId {
        club: 0,
        fighter: 4,
    };
    let challenge = Activity::Challenge(ColosseumId(0), four);
    assert_eq!(
        opponent(&mut rng, world, (challenge, 0, me), &only, &fought),
        Some((0, Contender::Rival(four)))
    );
    // A free agent registered there is met too.
    let agent = Contender::FreeAgent(2);
    only.set_activity(agent, arles.0);
    // The club's fighter meets the closest in Elo of those registered.
    let mut ranked = state.colosseums.clone();
    let elo = data.world.elo_start;
    ranked[0].ranking = [
        (Contender::Club(0), elo),
        (one, elo + 400),
        (agent, elo + 30),
    ]
    .map(|(contender, elo)| crate::colosseum::Rating { contender, elo })
    .to_vec();
    let near = (&ranked[..], world.1, world.2, world.3);
    for _ in 0..8 {
        assert_eq!(
            opponent(&mut rng, near, arles, &only, &fought),
            Some((0, agent))
        );
    }
    // A spiteful fighter meets first the one it bears a grudge against.
    let mut spiteful = me.clone();
    spiteful.traits = vec![Trait::Spiteful];
    let theirs = &state.free_agents[2];
    spiteful.grudges = vec![(theirs.id, theirs.name.clone())];
    for _ in 0..8 {
        assert_eq!(
            opponent(&mut rng, world, (arles.0, 0, &spiteful), &only, &fought),
            Some((0, agent))
        );
    }
    fought.push(one);
    assert_eq!(
        opponent(&mut rng, world, arles, &only, &fought),
        Some((0, agent))
    );
    fought.push(agent);
    assert!(opponent(&mut rng, world, arles, &only, &fought).is_some_and(|(_, r)| r != one));
}
