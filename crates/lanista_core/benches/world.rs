//! How long weeks take to play: ten seasons from a new game, the player's club following
//! its suggested decisions and signing free agents while it has room, and one week after
//! ten and after fifty seasons, to see whether an old world plays slower than a new one.
//! Playing the fifty seasons first takes under twenty seconds.
//! `cargo bench -p lanista_core --bench world`.

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use lanista_core::design_data::DesignData;
use lanista_core::state::{GameState, next_week};

/// Plays `weeks` weeks of `state` on the club's suggested decisions, its free places filled.
fn play(state: &mut GameState, weeks: u64, data: &DesignData) {
    for _ in 0..weeks {
        let decisions = state.recruiting_decisions(data);
        next_week(state, &decisions, data);
    }
}

fn benches(c: &mut Criterion) {
    let data = DesignData::load().expect("load the design data");
    let weeks = 10 * u64::from(data.calendar.season_weeks());
    let start = GameState::new(8, &data);
    let mut group = c.benchmark_group("world");
    group.sample_size(10);
    group.bench_function("ten seasons", |b| {
        b.iter_batched(
            || start.clone(),
            |mut state| play(black_box(&mut state), weeks, &data),
            BatchSize::LargeInput,
        );
    });
    group.finish();
    let first = start.clone();
    let mut old = start;
    play(&mut old, weeks, &data);
    let mut older = old.clone();
    play(&mut older, 4 * weeks, &data);
    for (name, state) in [
        ("first week", first),
        ("a week after ten seasons", old),
        ("a week after fifty seasons", older),
    ] {
        assert!(state.active_fighters() > 0, "{name}: the club is empty");
        c.bench_function(name, |b| {
            b.iter_batched(
                || state.clone(),
                // Returned, so criterion drops it outside the measure.
                |mut state| {
                    play(black_box(&mut state), 1, &data);
                    state
                },
                BatchSize::LargeInput,
            );
        });
    }
}

criterion_group!(world, benches);
criterion_main!(world);
