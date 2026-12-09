//! How long weeks take to play: ten seasons from a new game, the player's club following
//! its suggested decisions, and one week after those ten seasons, to see whether an old
//! world plays slower than a new one. `cargo bench -p lanista_core --bench world`.

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use lanista_core::design_data::DesignData;
use lanista_core::state::{GameState, next_week};

/// Plays `weeks` weeks of `state` on the club's suggested decisions.
fn play(state: &mut GameState, weeks: u64, data: &DesignData) {
    for _ in 0..weeks {
        let decisions = state.suggested_decisions(data);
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
    for (name, state) in [("first week", first), ("a week after ten seasons", old)] {
        c.bench_function(name, |b| {
            b.iter_batched(
                || state.clone(),
                |mut state| play(black_box(&mut state), 1, &data),
                BatchSize::LargeInput,
            );
        });
    }
}

criterion_group!(world, benches);
criterion_main!(world);
