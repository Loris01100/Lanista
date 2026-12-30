//! `batch --seeds 100 --min 40 --max 60 --matchup 70 --twins 1 --no-winner 1
//! --boldness 50`: plays every loadout
//! against every other one, both ways, in each arena kind on each element of the floor,
//! `--seeds` duels each (seeds 0 to n - 1), all with the standard stats and set up as a
//! colosseum's duel (`duel::loadout_duel`). Prints each class's and each loadout's win
//! rate against the other classes, how each loadout wins (kill, knock-out, limb cut off,
//! opponent giving up), the win rate of each loadout against each other one,
//! and each loadout's by arena kind and by element. Fails if a class's or a loadout's win
//! rate against the other classes is outside `--min` to `--max` %, if a loadout wins more
//! than `--matchup` % against another loadout (of its class or not), or if two loadouts of
//! a class are twins: their win rates differ by `--twins` points at most against every
//! other loadout, in every arena kind and on every element. Prints, for each pair of
//! loadouts, the fights without a winner (at the time limit, or without a survivor) in
//! each arena kind, and fails if more than `--no-winner` % of all fights have none.
//! The fighters are neutral and never give up, unless `--boldness` (0 to 100) gives both
//! one: it then sets when they give up and their chance to get up after a stun.

use std::process::ExitCode;

use lanista_core::combat::{ArenaKind, Element, Floor, TICKS_PER_SECOND};
use lanista_core::design_data::DesignData;
use lanista_core::duel::{loadout_duel, play};
use lanista_core::fighter::personality::TraitValue;
use lanista_core::fighter::{ClassId, Fighter};
use rayon::prelude::*;
use tools::{one_decimal, options};

/// One class in one of its loadouts.
struct Entry {
    class: ClassId,
    loadout: usize,
    name: String,
}

/// One duel to play: the indices of its two entries, of its arena kind and element in
/// their `ALL`, and its seed.
#[derive(Clone, Copy)]
struct Job {
    entries: [usize; 2],
    kind: usize,
    element: usize,
    seed: u64,
}

/// Without `--boldness`: neutral fighters, who fight to the death.
const TO_THE_DEATH: u64 = u64::MAX;

/// How a duel's loser went out of it.
#[derive(Clone, Copy)]
enum Defeat {
    Killed,
    KnockedOut,
    LimbCut,
    GaveUp,
}

impl Defeat {
    const NAMES: [&str; 4] = ["killed", "knocked out", "limb cut", "gave up"];

    fn of(loser: &Fighter) -> Self {
        if !loser.is_alive() {
            Self::Killed
        } else if loser.knocked_out {
            Self::KnockedOut
        } else if loser.severed.is_some() {
            Self::LimbCut
        } else {
            Self::GaveUp
        }
    }
}

/// A duel's winner, its index among the two fighters, with how it won, or None
/// (unfinished, or no survivor); and its duration in ticks.
type Outcome = (Option<(usize, Defeat)>, u32);

/// Wins out of fights.
#[derive(Clone, Copy, Default)]
struct Tally {
    wins: u64,
    fights: u64,
}

impl Tally {
    fn add(&mut self, won: bool) {
        self.fights += 1;
        self.wins += u64::from(won);
    }

    fn percent(self) -> String {
        one_decimal(self.wins * 100, self.fights)
    }

    /// Whether the win rate is below `min` or above `max` %.
    fn outside(self, min: u64, max: u64) -> bool {
        self.wins * 100 < min * self.fights || self.wins * 100 > max * self.fights
    }

    /// Whether the win rates of `self` and `other` differ by `points` at most.
    fn close_to(self, other: Self, points: u64) -> bool {
        let (a, b) = (self.wins * other.fights, other.wins * self.fights);
        a.abs_diff(b) * 100 <= points * self.fights * other.fights
    }
}

fn main() -> ExitCode {
    let defaults = [
        ("--seeds", 100),
        ("--min", 40),
        ("--max", 60),
        ("--matchup", 70),
        ("--twins", 1),
        ("--no-winner", 1),
        ("--boldness", TO_THE_DEATH),
    ];
    let [seeds, min, max, matchup, twins, no_winner, boldness] =
        match options(std::env::args().skip(1), defaults) {
            Ok([0, ..]) => {
                eprintln!("--seeds must be at least 1");
                return ExitCode::from(2);
            }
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

    let entries = entries(&data);
    let jobs = jobs(entries.len(), seeds);
    let outcomes = play_all(&data, &entries, &jobs, boldness);
    let tallies = Tallies::count(&data, &entries, &jobs, &outcomes);
    let fights = u64::try_from(jobs.len()).unwrap_or(u64::MAX);
    println!(
        "{fights} fights ({seeds} seeds per loadout pair, arena kind and element), \
         average duration {} s, without a winner: {}",
        one_decimal(tallies.ticks, fights * u64::from(TICKS_PER_SECOND)),
        tallies.no_winner,
    );
    let failures = tallies.print_classes(&data, (min, max))
        + tallies.print_loadouts(&entries, (min, max))
        + tallies.print_matchups(&entries, matchup)
        + tallies.print_twins(&entries, twins);
    tallies.print_defeats(&entries);
    tallies.print_floors(&entries);
    tallies.print_no_winner(&entries, seeds);
    let too_many = tallies.no_winner * 100 > no_winner * fights;
    if too_many {
        println!(
            "\n{} % of the fights without a winner, over {no_winner} %",
            one_decimal(tallies.no_winner * 100, fights)
        );
    }
    if failures > 0 {
        println!("\n{failures} win rate(s) out of balance");
    }
    if too_many || failures > 0 {
        return ExitCode::FAILURE;
    }
    println!("\nevery win rate in balance, fights without a winner under {no_winner} %");
    ExitCode::SUCCESS
}

/// Every class in each of its loadouts, in the order of `data/classes.ron`.
fn entries(data: &DesignData) -> Vec<Entry> {
    data.classes
        .iter()
        .zip(0..)
        .flat_map(|(class, id)| {
            class
                .loadouts
                .iter()
                .enumerate()
                .map(move |(loadout, l)| Entry {
                    class: ClassId(id),
                    loadout,
                    name: format!("{}/{}", class.key, l.key),
                })
        })
        .collect()
}

/// Every pair of different entries among `n`, both ways, in each arena kind on each
/// element, `seeds` times.
fn jobs(n: usize, seeds: u64) -> Vec<Job> {
    let mut jobs = Vec::new();
    for a in 0..n {
        for b in (0..n).filter(|&b| b != a) {
            for kind in 0..ArenaKind::ALL.len() {
                for element in 0..Element::ALL.len() {
                    jobs.extend((0..seeds).map(|seed| Job {
                        entries: [a, b],
                        kind,
                        element,
                        seed,
                    }));
                }
            }
        }
    }
    jobs
}

/// Each job's outcome, in the order of `jobs`, between fighters of `boldness`
/// ([`TO_THE_DEATH`] for neutral ones who never give up).
fn play_all(data: &DesignData, entries: &[Entry], jobs: &[Job], boldness: u64) -> Vec<Outcome> {
    let boldness = u32::try_from(boldness).ok().map(TraitValue::new);
    // Each fight is independent: parallel across fights, never inside one.
    jobs.par_iter()
        .map(|job| {
            let sides = job.entries.map(|e| (entries[e].class, entries[e].loadout));
            let floor = Floor::new(ArenaKind::ALL[job.kind], Element::ALL[job.element]);
            let mut arena = loadout_duel(data, sides, floor, job.seed);
            if let Some(boldness) = boldness {
                for f in &mut arena.fighters {
                    let personality = &mut f.condition.personality;
                    personality.boldness = boldness;
                    f.surrender_hp =
                        personality.surrender_hp(f.stats.hp, &data.fighter.personality);
                }
            }
            play(&mut arena);
            let winner = arena
                .is_over()
                .then(|| arena.fighters.iter().position(Fighter::is_fighting))
                .flatten()
                .map(|w| (w, Defeat::of(&arena.fighters[1 - w])));
            (winner, arena.tick)
        })
        .collect()
}

/// The wins added up, by entry index (by class index for `classes`).
struct Tallies {
    /// Against the other classes only.
    classes: Vec<Tally>,
    /// Against the other classes only.
    loadouts: Vec<Tally>,
    /// Wins against the other classes by how the loser went out (`Defeat`).
    defeats: Vec<[u64; Defeat::NAMES.len()]>,
    against: Vec<Vec<Tally>>,
    by_kind: Vec<[Tally; ArenaKind::ALL.len()]>,
    by_element: Vec<[Tally; Element::ALL.len()]>,
    ticks: u64,
    no_winner: u64,
    /// Fights without a winner, by pair of entries (the lower index first) and arena kind.
    no_winner_by_pair: Vec<Vec<[u64; ArenaKind::ALL.len()]>>,
}

impl Tallies {
    fn count(data: &DesignData, entries: &[Entry], jobs: &[Job], outcomes: &[Outcome]) -> Self {
        let n = entries.len();
        let mut t = Self {
            classes: vec![Tally::default(); data.classes.len()],
            loadouts: vec![Tally::default(); n],
            defeats: vec![[0; Defeat::NAMES.len()]; n],
            against: vec![vec![Tally::default(); n]; n],
            by_kind: vec![[Tally::default(); ArenaKind::ALL.len()]; n],
            by_element: vec![[Tally::default(); Element::ALL.len()]; n],
            ticks: 0,
            no_winner: 0,
            no_winner_by_pair: vec![vec![[0; ArenaKind::ALL.len()]; n]; n],
        };
        for (job, &(winner, duration)) in jobs.iter().zip(outcomes) {
            t.ticks += u64::from(duration);
            t.no_winner += u64::from(winner.is_none());
            let [a, b] = job.entries;
            t.no_winner_by_pair[a.min(b)][a.max(b)][job.kind] += u64::from(winner.is_none());
            for side in 0..2 {
                let (me, other) = (job.entries[side], job.entries[1 - side]);
                let won = winner.filter(|&(w, _)| w == side);
                t.against[me][other].add(won.is_some());
                t.by_kind[me][job.kind].add(won.is_some());
                t.by_element[me][job.element].add(won.is_some());
                if entries[me].class != entries[other].class {
                    let class = usize::try_from(entries[me].class.0).unwrap_or(usize::MAX);
                    t.classes[class].add(won.is_some());
                    t.loadouts[me].add(won.is_some());
                    if let Some((_, defeat)) = won {
                        t.defeats[me][defeat as usize] += 1;
                    }
                }
            }
        }
        t
    }

    /// Prints each class's win rate; how many are outside `min` to `max` %.
    fn print_classes(&self, data: &DesignData, (min, max): (u64, u64)) -> usize {
        let mut failures = 0;
        println!("\nwin rate against the other classes (aim: {min} to {max} %):");
        for (class, tally) in data.classes.iter().zip(&self.classes) {
            let flag = if tally.outside(min, max) {
                failures += 1;
                "  out of range"
            } else {
                ""
            };
            println!("  {:<16} {:>5} %{flag}", class.key, tally.percent());
        }
        failures
    }

    /// Prints each entry's win rate against the other classes; how many are outside
    /// `min` to `max` %.
    fn print_loadouts(&self, entries: &[Entry], (min, max): (u64, u64)) -> usize {
        let width = name_width(entries);
        let mut failures = 0;
        println!("\nwin rate of each loadout against the other classes (aim: {min} to {max} %):");
        for (entry, tally) in entries.iter().zip(&self.loadouts) {
            let flag = if tally.outside(min, max) {
                failures += 1;
                "  out of range"
            } else {
                ""
            };
            println!("  {:<width$} {:>5} %{flag}", entry.name, tally.percent());
        }
        failures
    }

    /// Prints the win rate of each entry against each other one, then those beating
    /// another entry more than `matchup` % of the time; how many these are.
    fn print_matchups(&self, entries: &[Entry], matchup: u64) -> usize {
        let width = name_width(entries);
        println!("\nwin rate of each row against each column (%):");
        print!("{:width$}   ", "");
        for i in 0..entries.len() {
            print!(" {i:>5}");
        }
        println!();
        let mut lopsided = Vec::new();
        for (a, entry) in entries.iter().enumerate() {
            print!("{a:>2} {:<width$}", entry.name);
            for (b, tally) in self.against[a].iter().enumerate() {
                if a == b {
                    print!(" {:>5}", ".");
                    continue;
                }
                print!(" {:>5}", tally.percent());
                if tally.outside(0, matchup) {
                    lopsided.push(format!(
                        "  {} beats {} {} % of the time",
                        entry.name,
                        entries[b].name,
                        tally.percent()
                    ));
                }
            }
            println!();
        }
        if !lopsided.is_empty() {
            println!("\nloadouts winning over {matchup} % against another one:");
            for line in &lopsided {
                println!("{line}");
            }
        }
        lopsided.len()
    }

    /// Prints the pairs of entries of a class whose win rates differ by `points` at most
    /// against every other entry, in every arena kind and on every element; how many
    /// these are.
    fn print_twins(&self, entries: &[Entry], points: u64) -> usize {
        let mut twins = Vec::new();
        for (a, first) in entries.iter().enumerate() {
            for (b, second) in entries.iter().enumerate().skip(a + 1) {
                if first.class == second.class && self.twins(a, b, points) {
                    twins.push(format!("  {} and {}", first.name, second.name));
                }
            }
        }
        if !twins.is_empty() {
            println!("\nloadouts of a class within {points} point(s) of each other everywhere:");
            for line in &twins {
                println!("{line}");
            }
        }
        twins.len()
    }

    /// Whether entries `a` and `b` win within `points` of each other against every
    /// other entry, in every arena kind and on every element.
    fn twins(&self, a: usize, b: usize, points: u64) -> bool {
        let close =
            |x: &[Tally], y: &[Tally]| x.iter().zip(y).all(|(&x, &y)| x.close_to(y, points));
        let others = (0..self.against.len()).filter(|&c| c != a && c != b);
        others
            .map(|c| (self.against[a][c], self.against[b][c]))
            .all(|(x, y)| x.close_to(y, points))
            && close(&self.by_kind[a], &self.by_kind[b])
            && close(&self.by_element[a], &self.by_element[b])
    }

    /// Prints each entry's win rate by arena kind and by element of the floor.
    fn print_floors(&self, entries: &[Entry]) {
        let width = name_width(entries);
        println!("\nwin rate by arena kind and by element of the floor (%):");
        print!("{:width$}", "");
        for kind in ArenaKind::ALL {
            print!(" {:>8}", format!("{kind:?}"));
        }
        print!("  |");
        for element in Element::ALL {
            print!(" {:>8}", format!("{element:?}"));
        }
        println!();
        for (a, entry) in entries.iter().enumerate() {
            print!("{:<width$}", entry.name);
            for tally in self.by_kind[a] {
                print!(" {:>8}", tally.percent());
            }
            print!("  |");
            for tally in self.by_element[a] {
                print!(" {:>8}", tally.percent());
            }
            println!();
        }
    }
}

impl Tallies {
    /// Prints how each entry's opponents of the other classes went out, in % of its wins.
    fn print_defeats(&self, entries: &[Entry]) {
        let width = name_width(entries);
        println!("\nhow each loadout wins against the other classes (% of its wins):");
        print!("{:width$}", "");
        for name in Defeat::NAMES {
            print!(" {name:>11}");
        }
        println!();
        for (entry, counts) in entries.iter().zip(&self.defeats) {
            print!("{:<width$}", entry.name);
            for &count in counts {
                print!(" {:>11}", one_decimal(count * 100, counts.iter().sum()));
            }
            println!();
        }
    }

    /// Prints, for each pair of entries with fights without a winner, how many of their
    /// fights end without one in each arena kind (out of `2 × seeds × elements`).
    fn print_no_winner(&self, entries: &[Entry], seeds: u64) {
        let width = name_width(entries);
        let per_kind = 2 * seeds * u64::try_from(Element::ALL.len()).unwrap_or(u64::MAX);
        println!("\nfights without a winner by pair and arena kind (out of {per_kind}):");
        print!("{:width$}  {:width$}", "", "");
        for kind in ArenaKind::ALL {
            print!(" {:>8}", format!("{kind:?}"));
        }
        println!();
        for (a, first) in entries.iter().enumerate() {
            for (b, second) in entries.iter().enumerate().skip(a + 1) {
                let counts = self.no_winner_by_pair[a][b];
                if counts.iter().all(|&c| c == 0) {
                    continue;
                }
                print!("{:<width$}  {:<width$}", first.name, second.name);
                for count in counts {
                    print!(" {count:>8}");
                }
                println!();
            }
        }
    }
}

/// The length of the longest entry name, to line the tables up.
fn name_width(entries: &[Entry]) -> usize {
    entries.iter().map(|e| e.name.len()).max().unwrap_or(0)
}
