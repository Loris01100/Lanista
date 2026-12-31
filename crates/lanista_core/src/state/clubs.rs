//! The clubs' lives at the off-season (wealth, ruin, closures and foundings) and the
//! staff's week, the player's and the rival clubs'.

use crate::calendar::SeasonPhase;
use crate::design_data::DesignData;
use crate::economy::{Flow, Transaction, Wealth};
use crate::fighter::career::Status;
use crate::ludus::Ludus;
use crate::relations::Club;
use crate::rivals::{self, RivalId};
use crate::staff::{self, Staff, StaffMove, StaffNews};

use super::transfers::release_rival;
use super::{GameState, News, WorldNews};

/// At the start of the off-season, each club's wealth follows its money
/// (`Wealth::next`); returns the player's club's new wealth if it changed.
pub(super) fn wealth_changes(state: &mut GameState, data: &DesignData) -> Option<Wealth> {
    if !off_season_starts(state, data) {
        return None;
    }
    let rules = &data.economy.wealth;
    for rival in state.rivals.iter_mut().filter(|r| r.is_open()) {
        rival.wealth = rival.wealth.next(rival.money, rules);
    }
    let wealth = state.wealth.next(state.money, rules);
    (wealth != state.wealth).then(|| {
        state.wealth = wealth;
        wealth
    })
}

/// At the start of the off-season, after the wealth changes, each poor club with less
/// money than `clubs.ruined_below` is ruined for the season, the others are not; one
/// ruined `clubs.ruined_seasons` in a row closes (`close_club`). Then as many clubs are
/// founded as closed, at least `clubs.founded`, never more than `clubs.max` open, each
/// with generated fighters up to `roster.wanted`.
pub(super) fn club_lives(state: &mut GameState, data: &DesignData) {
    if !off_season_starts(state, data) {
        return;
    }
    let rules = &data.world.clubs;
    let mut closed = 0;
    for club in 0..state.rivals.len() {
        let rival = &mut state.rivals[club];
        if !rival.is_open() {
            continue;
        }
        let ruined = rival.wealth == Wealth::Poor && rival.money < i64::from(rules.ruined_below);
        rival.ruined_seasons = if ruined { rival.ruined_seasons + 1 } else { 0 };
        if rival.ruined_seasons >= rules.ruined_seasons {
            close_club(state, club, data);
            closed += 1;
        }
    }
    let open = state.rivals.iter().filter(|r| r.is_open()).count();
    let room = usize::try_from(rules.max).map_or(0, |max| max.saturating_sub(open));
    let founded = closed.max(usize::try_from(rules.founded).unwrap_or(0));
    for _ in 0..founded.min(room) {
        let club = rivals::random_club(
            &mut state.rng,
            (&state.rivals, (&state.name, state.tunic)),
            data,
        );
        state.rivals.push(club);
        let club = state.rivals.len() - 1;
        state.fill_roster(club, data);
        state.news.push(News {
            week: state.week,
            what: WorldNews::Founded(club),
        });
    }
}

/// Rival club `club` closes: its fighters go to the market with their Elo and titles,
/// its staff leaves, and it plays no more.
fn close_club(state: &mut GameState, club: usize, data: &DesignData) {
    for fighter in 0..state.rivals[club].fighters.len() {
        if state.rivals[club].fighters[fighter].status == Status::Active {
            release_rival(state, RivalId { club, fighter }, data);
        }
    }
    let rival = &mut state.rivals[club];
    rival.staff = Staff::default();
    rival.closed = Some(state.week);
    state.news.push(News {
        week: state.week,
        what: WorldNews::Closed(club),
    });
}

/// Each rival club's changes of staff this week, in club order, among the candidates
/// the club and the clubs before it left (`rivals::staff_moves`, the posts of its
/// wealth, with its money for each share of the salaries), then its salaries, paid
/// once for every `fighters_per_salary` fighters in activity, even into debt. The market's week ends with them: no one else hires before the next.
pub(super) fn rival_staff(state: &mut GameState, data: &DesignData) {
    let market = &mut state.staff_market;
    for rival in state.rivals.iter_mut().filter(|r| r.is_open()) {
        let shares = i64::from(data.economy.staff.salary_shares(rival.active()));
        let money = rival.money / shares;
        let rules = (rival.rules(data), rivals::staff_posts(rival.wealth));
        let moves = rivals::staff_moves(&rival.staff, money, rules, market);
        staff::make_moves(&mut rival.staff, market, &moves, money);
        let salaries: u32 = rival.staff.salaries().sum();
        rival.money -= i64::from(salaries) * shares;
    }
    staff::age_market(market);
}

/// The families, by index, whose specialty title `ludus` holds.
pub(super) fn held_titles(ludus: &Ludus, data: &DesignData) -> Vec<usize> {
    let held: Vec<&String> = ludus.titles(&data.ludus).map(|f| &f.key).collect();
    (0..data.ludus.families.len())
        .filter(|&i| held.contains(&&data.ludus.families[i].key))
        .collect()
}

/// Tells the world of each title in `now` that `club` did not hold `before`.
pub(super) fn tell_titles(state: &mut GameState, club: Club, before: &[usize], now: &[usize]) {
    for &family in now.iter().filter(|f| !before.contains(f)) {
        state.news.push(News {
            week: state.week,
            what: WorldNews::Specialty(club, family),
        });
    }
}

/// Each open rival club's ludus this week: one move toward its wealth's plan
/// (`Ludus::rival_move`), keeping its `Rival::building_reserve` and only if it would not
/// change its staff's moves (the staff first), then the upkeep of its buildings, even
/// into debt, and a week of work; the titles it wins are news.
pub(super) fn rival_ludus(state: &mut GameState, data: &DesignData) {
    for club in 0..state.rivals.len() {
        let market = &state.staff_market;
        let rival = &mut state.rivals[club];
        if !rival.is_open() {
            continue;
        }
        let before = held_titles(&rival.ludus, data);
        let reserve = rival.building_reserve(data);
        let shares = i64::from(data.economy.staff.salary_shares(rival.active()));
        let rules = (rival.rules(data), rivals::staff_posts(rival.wealth));
        let staff_with =
            |money: i64| rivals::staff_moves(&rival.staff, money / shares, rules, market);
        let wanted = rival
            .ludus
            .rival_move(rival.wealth, (rival.money, reserve), &data.ludus)
            .and_then(|m| Some((m, rival.ludus.cost(m, &data.ludus)?)))
            .filter(|&(_, cost)| {
                staff_with(rival.money - i64::from(cost)) == staff_with(rival.money)
            });
        if let Some((m, cost)) = wanted {
            rival.ludus.make(m, rival.money, &data.ludus);
            rival.money -= i64::from(cost);
        }
        let (upkeep, _) = rival.ludus.week(&data.ludus);
        rival.money -= i64::from(upkeep);
        let now = held_titles(&rival.ludus, data);
        tell_titles(state, Club::Rival(club), &before, &now);
    }
}

/// The changes of staff `moves` made before the week, the first for each post, each
/// if still allowed at its turn (`GameState::may_staff`), then the salaries paid in
/// `ledger`, post by post, as many times as the club's fighters make it, even into
/// debt; returns the changes made.
pub(super) fn staff_week(
    state: &mut GameState,
    moves: &[StaffMove],
    data: &DesignData,
    ledger: &mut Vec<Transaction>,
) -> Vec<StaffNews> {
    let shares = i64::from(state.salary_shares(data));
    let made = staff::make_moves(
        &mut state.staff,
        &mut state.staff_market,
        moves,
        state.money / shares,
    );
    for salary in state.staff.salaries() {
        let amount = -i64::from(salary) * shares;
        state.money += amount;
        ledger.push(Transaction {
            fighter: None,
            flow: Flow::Salary,
            amount,
        });
    }
    made
}

/// Whether the week played starts the off-season.
pub(super) fn off_season_starts(state: &GameState, data: &DesignData) -> bool {
    let today = state.date(data);
    let calendar = &data.calendar;
    today.phase(calendar) == SeasonPhase::OffSeason
        && today.week == calendar.competition_weeks + calendar.great_event_weeks + 1
}
