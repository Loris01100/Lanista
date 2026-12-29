//! `save_size --seed 7 --seasons 10`: plays a game of suggested decisions, the club's
//! free places filled, and, after
//! the first, third, 25th and every tenth season up to `--seasons`, prints the save's
//! weight, the time to write and read it, the state's size in memory, and what weighs
//! most in the save, with array elements put together (`rivals[].fighters[].journal`),
//! and the share of the fighters no longer active.

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use lanista_core::design_data::DesignData;
use lanista_core::save::{from_json, to_json};
use lanista_core::state::{GameState, next_week};
use serde_json::Value;
use tools::{one_decimal, options};

/// Paths deeper than this are counted in their parent.
const DEPTH: usize = 4;
/// The heaviest paths printed.
const SHOWN: usize = 25;

/// The system allocator, counting the bytes allocated and not yet freed, to weigh the
/// state in memory.
struct Counting;

/// Bytes allocated through `Counting` and not yet freed.
static LIVE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to `System` unchanged; only a counter is kept beside it.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's guarantees for `alloc`, passed on.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's guarantees for `dealloc`, passed on.
        unsafe { System.dealloc(ptr, layout) };
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller's guarantees for `realloc`, passed on.
        let new = unsafe { System.realloc(ptr, layout, new_size) };
        if !new.is_null() {
            LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
            LIVE.fetch_add(new_size, Ordering::Relaxed);
        }
        new
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn main() -> ExitCode {
    let [seed, seasons] =
        match options(std::env::args().skip(1), [("--seed", 7), ("--seasons", 10)]) {
            Ok(values) => values,
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        };
    let data = match DesignData::load() {
        Ok(data) => data,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let mut state = GameState::new(seed, &data);
    for season in 1..=seasons {
        for _ in 0..data.calendar.season_weeks() {
            let decisions = state.recruiting_decisions(&data);
            next_week(&mut state, &decisions, &data);
        }
        let shown =
            season == 1 || season == 3 || season % 10 == 0 || season == 25 || season == seasons;
        if shown && let Err(e) = report(season, &state, &data) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// Prints the save of `state` after `season` seasons.
fn report(season: u64, state: &GameState, data: &DesignData) -> Result<(), String> {
    let start = Instant::now();
    let json = to_json(state);
    let written = start.elapsed();
    let start = Instant::now();
    from_json(&json, data).map_err(|e| e.to_string())?;
    let read = start.elapsed();
    // A clone allocates as much as the state holds on the heap, with no spare capacity.
    let before = LIVE.load(Ordering::Relaxed);
    let copy = state.clone();
    let heap = LIVE.load(Ordering::Relaxed) - before;
    drop(copy);
    let value: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    println!(
        "season {season}: {} MB, written in {} ms, read in {} ms, {} MB in memory",
        megabytes(json.len()),
        written.as_millis(),
        read.as_millis(),
        megabytes(heap + size_of::<GameState>())
    );
    let fighters = value["state"]["rivals"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["fighters"].as_array())
        .flatten()
        .chain(
            value["state"]["free_agents"]
                .as_array()
                .into_iter()
                .flatten(),
        )
        .chain(value["state"]["fighters"].as_array().into_iter().flatten());
    let (mut gone, mut gone_bytes, mut all) = (0, 0, 0);
    for fighter in fighters {
        all += 1;
        if fighter["status"] != "Active" {
            gone += 1;
            gone_bytes += fighter.to_string().len();
        }
    }
    println!(
        "  {gone} of {all} fighters retired, dead, sold or released: {} %",
        one_decimal(1000 * gone_bytes as u64, json.len() as u64 * 10)
    );
    let mut weights = BTreeMap::new();
    weigh(&value["state"], "", 0, &mut weights);
    let mut heaviest: Vec<_> = weights.into_iter().collect();
    heaviest.sort_by_key(|(path, bytes)| (std::cmp::Reverse(*bytes), path.clone()));
    for (path, bytes) in heaviest.into_iter().take(SHOWN) {
        let share = one_decimal(1000 * bytes as u64, json.len() as u64 * 10);
        println!("  {share:>5} %  {:>7} kB  {path}", bytes / 1000);
    }
    Ok(())
}

/// Megabytes with one decimal.
fn megabytes(bytes: usize) -> String {
    one_decimal(bytes as u64, 1_000_000)
}

/// Adds to `weights` the compact size of `value` at `path` and of what it holds down
/// to `DEPTH`, array elements under one path.
fn weigh(value: &Value, path: &str, depth: usize, weights: &mut BTreeMap<String, usize>) {
    if depth > 0 {
        *weights.entry(path.to_owned()).or_default() += value.to_string().len();
    }
    if depth == DEPTH {
        return;
    }
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                weigh(field, &path, depth + 1, weights);
            }
        }
        Value::Array(elements) => {
            let path = format!("{path}[]");
            for element in elements {
                // The array's own size is already counted: only its elements' fields.
                if let Value::Object(fields) = element {
                    for (key, field) in fields {
                        weigh(field, &format!("{path}.{key}"), depth + 1, weights);
                    }
                }
            }
        }
        _ => {}
    }
}
