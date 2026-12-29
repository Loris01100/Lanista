//! Contracts, upkeep, staff, the ludus and care: what the club pays.

use super::*;

#[test]
fn a_contract_is_renewed_in_its_last_season_or_ends_at_the_off_season() {
    use crate::fighter::morale::Morale;
    let data = data();
    let rules = &data.economy.contracts;
    let mut state = game(7, &data);
    // Worth enough for its wage not to round.
    state.fighters[0].stats = state.fighters[0].stats.map(|v| v * 10);
    let asked = GameState::asked_terms(&state.fighters[0], &data);
    // Not in its last season yet.
    assert!(!state.may_move(Move::Renew(0, asked), &data));
    let calendar = &data.calendar;
    // The great event's last week: the off-season starts next week.
    state.week = u64::from(calendar.competition_weeks + calendar.great_event_weeks);
    state.fighters[0].contract.as_mut().unwrap().ends = 1;
    let renew = |terms| Decisions {
        moves: vec![Move::Renew(0, terms)],
        ..plan(Activity::Rest, false)
    };
    // A happy fighter takes less than it asks, a bonus making up for it.
    let haggled = Terms {
        wage: percent_of(asked.wage, 100 - rules.haggle_percent),
        win_bonus: asked.wage,
        seasons: 1,
    };
    let mut happy = state.clone();
    happy.fighters[0].morale = Morale::new(100);
    let summary = next_week(&mut happy, &renew(haggled), &data);
    assert_eq!(summary.market, [MarketNews::Renewed(0)]);
    assert_eq!(happy.fighters[0].contract, Some(haggled.signed(1)));
    next_week(&mut happy, &plan(Activity::Rest, false), &data);
    assert_eq!(happy.fighters[0].status, Status::Active);
    // Unhappy, it wants all it asks, and resents being offered less.
    state.fighters[0].morale = Morale::new(rules.renewal_morale);
    let low = Terms {
        win_bonus: 0,
        ..haggled
    };
    let summary = next_week(&mut state, &renew(low), &data);
    assert_eq!(summary.market, [MarketNews::TermsRefused(0)]);
    assert!(state.fighters[0].morale.value() < rules.renewal_morale);
    // Now too unhappy to renew at all: it leaves as the off-season starts.
    let summary = next_week(&mut state, &renew(asked), &data);
    assert_eq!(
        summary.market[..2],
        [MarketNews::RenewalRefused(0), MarketNews::ContractEnded(0)]
    );
    assert_eq!(state.fighters[0].status, Status::Released);
    assert!(!state.may_move(Move::Renew(0, asked), &data));
}

#[test]
fn upkeep_and_training_are_paid() {
    let data = data();
    let economy = &data.economy;
    let mut state = game(7, &data);
    let summary = next_week(&mut state, &plan(Activity::Train, false), &data);
    let cost = i64::from(economy.training_cost);
    let upkeep = i64::from(economy.upkeep);
    let wage = i64::from(state.fighters[0].contract.unwrap().wage);
    let modest = &economy.wealth.modest;
    assert_eq!(
        flows(&summary),
        [
            (Flow::Training, -cost),
            (Flow::Upkeep, -upkeep),
            (Flow::Wage, -wage)
        ]
    );
    assert_eq!(
        state.money,
        i64::from(modest.starting_money) - cost - upkeep - wage
    );
}

#[test]
fn a_week_the_money_cannot_pay_for_is_foreseen() {
    let data = data();
    let mut state = game(7, &data);
    let second = state.fighters[0].clone();
    state.fighters.push(second);
    let week = WeekPlan {
        activity: Activity::Train,
        ..state.suggested_plan(0, &data)
    };
    let mut decisions = Decisions {
        plans: vec![week, week],
        ..Decisions::default()
    };
    let cost = i64::from(state.training_cost(&data));
    let upkeep = i64::from(data.economy.upkeep);
    let wage = i64::from(state.fighters[0].contract.unwrap().wage);
    // The first trains and is paid for, the second is left a coin short.
    state.money = cost + upkeep + wage + cost - 1;
    assert_eq!(state.unpaid(&decisions, &data), [false, true]);
    state.money += 1;
    assert_eq!(state.unpaid(&decisions, &data), [false, false]);
    // As the week does it.
    state.money = cost - 1;
    assert_eq!(state.unpaid(&decisions, &data), [true, true]);
    // A construction decided this week is paid before the fighters.
    let price = i64::from(data.ludus.buildings[0].price);
    state.money = price + cost + upkeep + wage + cost - 1;
    let build = LudusMove::Build {
        plot: usize::try_from(data.ludus.start).unwrap(),
        building: 0,
    };
    decisions.ludus = vec![build];
    assert_eq!(state.unpaid(&decisions, &data), [false, true]);
    decisions.ludus.clear();
    assert_eq!(state.unpaid(&decisions, &data), [false, false]);
    state.money = cost - 1;
    let summary = next_week(&mut state, &decisions, &data);
    let report = summary.reports[0].as_ref().unwrap();
    assert_eq!(report.plan.activity, Activity::Rest);
}

#[test]
fn the_forecast_is_the_week_played_with_new_staff_and_more_fighters() {
    let data = data();
    let mut start = game(7, &data);
    let hires = [(Role::Trainer, 3), (Role::Doctor, 2)]
        .map(|(role, level)| StaffMove::Hire(offered(&mut start, role, level, &data)));
    let one = start.fighters[0].clone();
    // One more fighter than a salary covers: each is paid twice.
    let many = usize::try_from(data.economy.staff.fighters_per_salary).unwrap() + 1;
    for fighters in [1, many] {
        start.fighters = vec![one.clone(); fighters];
        let week = WeekPlan {
            activity: Activity::Train,
            ..start.suggested_plan(0, &data)
        };
        let mut staffed = start.clone();
        staffed.money = 10_000;
        let hire = Decisions {
            plans: vec![week; fighters],
            staff: hires.to_vec(),
            ..Decisions::default()
        };
        next_week(&mut staffed, &hire, &data);
        staffed.fighters.clone_from(&start.fighters);
        let keep = Decisions {
            staff: vec![],
            ..hire.clone()
        };
        let dismiss = Decisions {
            staff: vec![StaffMove::Dismiss(Role::Trainer)],
            ..hire.clone()
        };
        for (club, decisions) in [(&start, &hire), (&staffed, &keep), (&staffed, &dismiss)] {
            let mut cut = Vec::new();
            for money in (0..1_000).step_by(5) {
                let mut state = club.clone();
                state.money = money;
                let foreseen = state.unpaid(decisions, &data);
                let summary = next_week(&mut state, decisions, &data);
                let played: Vec<bool> = summary
                    .reports
                    .iter()
                    .zip(&decisions.plans)
                    .map(|(r, plan)| r.as_ref().unwrap().plan != *plan)
                    .collect();
                assert_eq!(foreseen, played, "{fighters} fighters, {money} coins");
                cut.extend(played);
            }
            assert!(cut.contains(&true) && cut.contains(&false));
        }
    }
}

#[test]
fn a_trainer_is_paid_every_week_and_sets_the_session_s_price() {
    let data = data();
    let mut state = game(7, &data);
    let trainer = data.economy.staff.trainer(3).unwrap();
    let mut train = plan(Activity::Train, false);
    train.staff = vec![StaffMove::Hire(offered(
        &mut state,
        Role::Trainer,
        3,
        &data,
    ))];
    let summary = next_week(&mut state, &train, &data);
    assert_eq!(summary.staff, [StaffNews::Hired(Role::Trainer, 3)]);
    assert_eq!(state.staff.level(Role::Trainer), Some(3));
    assert_eq!(summary.ledger[0].fighter, None);
    let salary = (Flow::Salary, -i64::from(trainer.salary));
    let session = (Flow::Training, -i64::from(trainer.training_cost));
    assert_eq!(flows(&summary)[..2], [salary, session]);
    // Paid on, without a new decision.
    let summary = next_week(&mut state, &plan(Activity::Rest, false), &data);
    assert_eq!(summary.staff, []);
    assert_eq!(flows(&summary)[0], salary);
    let mut dismiss = plan(Activity::Rest, false);
    dismiss.staff = vec![StaffMove::Dismiss(Role::Trainer)];
    let summary = next_week(&mut state, &dismiss, &data);
    assert_eq!(state.staff.trainer, None);
    assert!(
        flows(&summary)
            .iter()
            .all(|&(flow, _)| flow != Flow::Salary)
    );
}

#[test]
fn a_candidate_on_the_market_is_hired_only_with_a_first_salary() {
    let data = data();
    let mut state = game(7, &data);
    let first = offered(&mut state, Role::Trainer, 1, &data);
    assert!(state.may_staff(StaffMove::Hire(first), &data));
    assert!(!state.may_staff(StaffMove::Hire(first + 1), &data));
    assert!(!state.may_staff(StaffMove::Dismiss(Role::Trainer), &data));
    state.money = 0;
    let mut hire = plan(Activity::Rest, false);
    hire.staff = vec![StaffMove::Hire(first)];
    let summary = next_week(&mut state, &hire, &data);
    assert_eq!(summary.staff, []);
    assert_eq!(state.staff.trainer, None);
    // A trainer already there is paid even into debt.
    state.staff = Staff::of_levels(&[(Role::Trainer, 1)], &data.economy.staff);
    state.money = 0;
    next_week(&mut state, &plan(Activity::Rest, false), &data);
    assert!(state.money < 0);
    let second = offered(&mut state, Role::Trainer, 2, &data);
    assert!(!state.may_staff(StaffMove::Hire(second), &data));
}

#[test]
fn the_ludus_is_paid_when_decided_then_its_upkeep_each_week() {
    let data = data();
    let mut state = game(7, &data);
    let rules = &data.ludus;
    let owned = |state: &GameState| state.ludus.owned.iter().filter(|&&o| o).count();
    assert_eq!(owned(&state), 1);
    let start = usize::try_from(rules.start).unwrap();
    let building = &rules.buildings[0];
    let build = LudusMove::Build {
        plot: start,
        building: 0,
    };
    // Too poor to build: the move is dropped.
    state.money = i64::from(building.price) - 1;
    let mut week = plan(Activity::Rest, false);
    week.ludus = vec![build];
    let summary = next_week(&mut state, &week, &data);
    assert!(
        flows(&summary)
            .iter()
            .all(|&(f, _)| f != Flow::Construction)
    );
    assert_eq!(state.ludus.plots[start], None);
    state.money = i64::from(building.price + rules.parcel_prices[0]);
    let parcel = LudusMove::BuyParcel(start + 1);
    week.ludus = vec![build, parcel, LudusMove::BuyParcel(start - 1)];
    let summary = next_week(&mut state, &week, &data);
    let paid = flows(&summary);
    assert!(paid.contains(&(Flow::Construction, -i64::from(building.price))));
    assert!(paid.contains(&(Flow::Parcel, -i64::from(rules.parcel_prices[0]))));
    assert_eq!(owned(&state), 2);
    // Its upkeep once it stands, even into debt.
    for _ in 1..building.weeks {
        next_week(&mut state, &plan(Activity::Rest, false), &data);
    }
    state.money = 0;
    let summary = next_week(&mut state, &plan(Activity::Rest, false), &data);
    assert!(flows(&summary).contains(&(Flow::Maintenance, -i64::from(building.upkeep))));
    assert!(state.money < 0);
}

#[test]
fn buildings_standing_act_on_the_fighters_weeks() {
    let data = data();
    let mut bare = game(7, &data);
    bare.fighters[0].morale = Morale::neutral();
    bare.fighters[0].form = Form::new(50);
    let mut built = bare.clone();
    let building = |key: &str| data.ludus.buildings.iter().position(|b| b.key == key);
    for (plot, key) in ["grenier", "dortoirs", "bains", "infirmerie"]
        .into_iter()
        .enumerate()
    {
        built.ludus.plots[plot] = Some(Site {
            building: building(key).unwrap(),
            weeks_left: 0,
        });
    }
    // The infirmary needs a doctor.
    let care = |state: &GameState| state.staff_effects(&data).medicine.care_weeks_off_percent;
    assert_eq!(care(&built), care(&bare));
    built.staff = Staff::of_levels(&[(Role::Doctor, 1)], &data.economy.staff);
    bare.staff = built.staff.clone();
    assert_eq!(care(&built), care(&bare) + 10);
    let summary = next_week(&mut built, &plan(Activity::Rest, false), &data);
    next_week(&mut bare, &plan(Activity::Rest, false), &data);
    let upkeep = percent_of(data.economy.upkeep, 80);
    assert!(flows(&summary).contains(&(Flow::Upkeep, -i64::from(upkeep))));
    assert!(built.fighters[0].morale > bare.fighters[0].morale);
    assert!(built.fighters[0].form > bare.fighters[0].form);
}

#[test]
fn a_trainer_spares_form_at_training() {
    let data = data();
    let mut alone = game(7, &data);
    // A nonchalant would lose more form, and spare more of it.
    alone.fighters[0].traits.clear();
    let mut coached = alone.clone();
    coached.staff = Staff::of_levels(&[(Role::Trainer, 5)], &data.economy.staff);
    next_week(&mut alone, &plan(Activity::Train, false), &data);
    next_week(&mut coached, &plan(Activity::Train, false), &data);
    let spared = data.economy.staff.trainer(5).unwrap().coaching.form_spared;
    assert_eq!(
        coached.fighters[0].form.value(),
        alone.fighters[0].form.value() + spared
    );
}

#[test]
fn a_broke_club_rests_without_care_and_runs_into_debt() {
    let data = data();
    let mut state = game(7, &data);
    state.money = 0;
    state.fighters[0].injuries.push(Injury {
        location: Location::Body,
        severity: Severity::Medium,
        weeks_left: 4,
    });
    let summary = next_week(&mut state, &plan(Activity::Train, true), &data);
    let report = summary.reports[0].as_ref().unwrap();
    assert_eq!(report.plan, REST);
    let wage = state.fighters[0].contract.unwrap().wage;
    assert_eq!(state.money, -i64::from(data.economy.upkeep + wage));
}

#[test]
fn each_post_is_hired_once_a_week_and_paid_in_turn() {
    let data = data();
    let mut state = game(7, &data);
    let staff = &data.economy.staff;
    let mut week = plan(Activity::Rest, false);
    week.staff = vec![
        StaffMove::Hire(offered(&mut state, Role::Recruiter, 2, &data)),
        StaffMove::Hire(offered(&mut state, Role::Doctor, 4, &data)),
        // A second change for the same post does not count.
        StaffMove::Hire(offered(&mut state, Role::Recruiter, 5, &data)),
    ];
    let summary = next_week(&mut state, &week, &data);
    assert_eq!(
        summary.staff,
        [
            StaffNews::Hired(Role::Recruiter, 2),
            StaffNews::Hired(Role::Doctor, 4)
        ]
    );
    assert_eq!(
        Role::ALL.map(|r| state.staff.level(r)),
        [None, Some(4), Some(2)]
    );
    let salary = |s: u32| (Flow::Salary, -i64::from(s));
    assert_eq!(
        flows(&summary)[..2],
        [
            salary(staff.doctor(4).unwrap().salary),
            salary(staff.recruiter(2).unwrap().salary)
        ]
    );
    assert_eq!(state.scouting(&data), staff.recruiter(2).unwrap().scouting);
    // Candidates come back for each post by the next week.
    for role in Role::ALL {
        let candidates = state
            .staff_market
            .iter()
            .filter(|c| c.person.role() == role);
        assert_eq!(candidates.count(), 3);
    }
}

#[test]
fn the_doctor_sets_the_price_of_care() {
    let data = data();
    let mut state = game(7, &data);
    state.staff = Staff::of_levels(&[(Role::Doctor, 5)], &data.economy.staff);
    state.fighters[0].injuries.push(Injury {
        location: Location::Body,
        severity: Severity::Severe,
        weeks_left: 8,
    });
    let medicine = data.economy.staff.doctor(5).unwrap().medicine;
    let price = state.fighters[0].care_cost(&state.care_rules(&data));
    let usual = state.fighters[0].care_cost(&data.fighter.care);
    assert_eq!(price, usual * medicine.care_cost_percent / 100);
    let summary = next_week(&mut state, &plan(Activity::Rest, true), &data);
    assert_eq!(flows(&summary)[1], (Flow::Care, -i64::from(price)));
    let kept = data.fighter.care.weeks_kept_percent - medicine.care_weeks_off_percent;
    // Care, then a week of healing.
    assert_eq!(
        state.fighters[0].injuries[0].weeks_left,
        (8 * kept).div_ceil(100) - 1
    );
}

#[test]
fn care_is_paid_when_the_club_can() {
    let data = data();
    let mut state = game(7, &data);
    state.fighters[0].injuries.push(Injury {
        location: Location::Body,
        severity: Severity::Medium,
        weeks_left: 4,
    });
    let price = state.fighters[0].care_cost(&data.fighter.care);
    assert!(price > 0);
    let summary = next_week(&mut state, &plan(Activity::Rest, true), &data);
    assert_eq!(flows(&summary)[0], (Flow::Care, -i64::from(price)));
}
