use super::melee::{melee_entries, pact_reason};
use super::outsiders::opponent;
use super::transfers::{
    buy_from_rival, market_moves, release_rival, rich_purchases, rival_signings, weakest,
};
use super::*;
use crate::colosseum::title_kept;
use crate::combat::{ArenaKind, Element, Floor};
use crate::economy::Flow;
use crate::fighter::appearance::Appearance;
use crate::fighter::form::Form;
use crate::fighter::injury::{Injury, Location, Severity};
use crate::fighter::melee::Pact;
use crate::fighter::morale::Morale;
use crate::ludus::{LudusMove, Site};
use crate::market::MarketNews;
use crate::rivals::Profile;
use crate::staff::{Person, Role, StaffNews};
use rand::{RngExt, SeedableRng};

/// The shipped data cut down to the world most tests were written for: three rival
/// clubs, all in Europe, that never close nor are joined by new ones, and its first
/// two colosseums, Arles and Rome, of fifteen residents each.
fn data() -> DesignData {
    let mut data = DesignData::load().unwrap();
    let world = &mut data.world;
    world.clubs.count = 3;
    world.clubs.founded = 0;
    world.clubs.ruined_seasons = u32::MAX;
    world.clubs.continents = vec![(1, Continent::Europe)];
    world.colosseums.truncate(2);
    for colosseum in &mut world.colosseums {
        colosseum.residents = 15;
    }
    data
}

/// A game from `seed` with a modest club (see `game_of`).
fn game(seed: u64, data: &DesignData) -> GameState {
    game_of(seed, Wealth::Modest, data)
}

/// A game from `seed` with a club of `wealth` on `continent`, its first fighter the
/// first starter.
fn started(seed: u64, wealth: Wealth, continent: Continent, data: &DesignData) -> GameState {
    let mut state = GameState::found(seed, (wealth, continent), None, data);
    state.pick_starter(state.starters[0], data);
    state
}

/// A game from `seed` with a club of `wealth`, whose rival clubs are, in order, a
/// cautious and rich one, an aggressive and poor one, then a modest merchant, each
/// with its wealth's starting money.
fn game_of(seed: u64, wealth: Wealth, data: &DesignData) -> GameState {
    let mut state = started(seed, wealth, Continent::Europe, data);
    let clubs = [
        (Profile::Cautious, Wealth::Rich),
        (Profile::Aggressive, Wealth::Poor),
        (Profile::Merchant, Wealth::Modest),
    ];
    for (rival, (profile, wealth)) in state.rivals.iter_mut().zip(clubs) {
        rival.profile = profile;
        rival.wealth = wealth;
        rival.money = i64::from(data.economy.wealth.get(wealth).starting_money);
    }
    state
}

fn plan(activity: Activity, care: bool) -> Decisions {
    Decisions {
        plans: vec![WeekPlan {
            activity,
            care,
            refused: Refused::NONE,
            loadout: 0,
            focus: None,
        }],
        ..Decisions::default()
    }
}

/// Signing free agent `a` on the terms it asks for.
fn sign(state: &GameState, a: usize, data: &DesignData) -> Move {
    Move::Sign(a, GameState::asked_terms(&state.free_agents[a], data))
}

fn moves(moves: &[Move]) -> Decisions {
    Decisions {
        plans: vec![REST],
        orders: Vec::new(),
        moves: moves.to_vec(),
        ..Decisions::default()
    }
}

fn flows(summary: &WeekSummary) -> Vec<(Flow, i64)> {
    summary.ledger.iter().map(|t| (t.flow, t.amount)).collect()
}

/// Why rival club `club`'s relation moved, oldest first.
fn reasons(state: &GameState, club: usize) -> Vec<Reason> {
    state
        .relations
        .get(&club)
        .map_or_else(Vec::new, |r| r.changes.iter().map(|c| c.why).collect())
}

/// Puts someone for `role`, exactly as `level` is, on the market; returns its place.
fn offered(state: &mut GameState, role: Role, level: u32, data: &DesignData) -> usize {
    let person = Person::of_level(role, level, &data.economy.staff).unwrap();
    state.staff_market.push(Candidate {
        person,
        weeks_left: 1,
    });
    state.staff_market.len() - 1
}

/// A game of seed 7 whose fighter leads Rome's ranking.
fn top_of_rome(data: &DesignData) -> GameState {
    let mut state = game(1, data);
    state.colosseums[1].ranking.insert(
        0,
        crate::colosseum::Rating {
            contender: Contender::Club(0),
            elo: 1100,
        },
    );
    state
}

/// The rival fighter ranked `rank` in Rome.
fn ranked(state: &GameState, rank: usize) -> RivalId {
    let Contender::Rival(id) = state.colosseums[1].ranking[rank].contender else {
        panic!("a rival fighter at rank {rank}");
    };
    id
}

mod fights;
mod market;
mod money;
mod off_season;
mod opening;
mod world;
