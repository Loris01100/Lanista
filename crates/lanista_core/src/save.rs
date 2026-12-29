//! Saves: the [`GameState`] as compact JSON, with a version number. Until the Steam release,
//! only saves of the current [`VERSION`] are read.

use serde::Serialize;
use serde_json::Value;

use crate::design_data::DesignData;
use crate::fighter::career::CareerFighter;
use crate::staff::{DoctorRules, Person, RecruiterRules, Staff, TrainerRules};
use crate::state::GameState;

/// Version written in new saves; a save of another version is refused. Until the Steam
/// release, saves are not migrated: a change to the saved types may make older saves
/// unreadable, and the game then starts anew. At the release, versions start again from
/// this one, with a migration from each version to the next.
pub const VERSION: u64 = 1;

/// Highest stat or potential a save may give a fighter: far above any reached in play,
/// and low enough that adding up a fighter's stats never overflows.
pub const MAX_STAT: u32 = 10_000;

/// Highest age, number of fights (won, lost, drawn, on a great stage, won in a row),
/// trainings or rests in a row, or weeks observed a save may give a fighter: far above
/// any reached in play, and low enough that adding them up never overflows; the same for
/// a title's defenses in one reign.
pub const MAX_COUNT: u32 = 1_000_000;

#[derive(Serialize)]
struct Save<'a> {
    version: u64,
    /// The game's build that wrote the save, to know where a save a player sends comes
    /// from; not read back.
    #[serde(skip_serializing_if = "Option::is_none")]
    build: Option<&'a str>,
    state: &'a GameState,
}

/// Why a save could not be read.
#[derive(Debug)]
pub enum SaveError {
    /// Not JSON, or not the expected fields.
    Json(serde_json::Error),
    /// No version, or another than [`VERSION`].
    Version(Option<u64>),
    /// A fighter of a class missing from the design data.
    UnknownClass(u32),
    /// A fighter's stat or potential above [`MAX_STAT`].
    StatTooHigh(u32),
    /// A fighter's age, fights, weeks in a row or weeks observed, or a title's defenses,
    /// above [`MAX_COUNT`].
    CountTooHigh(u32),
    /// A fighter's ease with a loadout above 100 %.
    EaseTooHigh(u32),
    /// A number of a staff member's rules above [`MAX_STAT`], or a recruiter's
    /// potential range or a doctor's after-effects spared above 100 %.
    StaffRuleTooHigh(u32),
    /// A fighter on the transfer list or kept who is not in the club.
    UnknownClubFighter(usize),
    /// A starter offered who is not among the free agents.
    UnknownStarter(usize),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(e) => write!(f, "{e}"),
            Self::Version(None) => write!(f, "no version"),
            Self::Version(Some(v)) => write!(f, "version {v} instead of {VERSION}"),
            Self::UnknownClass(c) => write!(f, "unknown class {c}"),
            Self::StatTooHigh(v) => write!(f, "stat {v} above {MAX_STAT}"),
            Self::CountTooHigh(n) => write!(f, "count {n} above {MAX_COUNT}"),
            Self::EaseTooHigh(e) => write!(f, "ease {e} % above 100 %"),
            Self::StaffRuleTooHigh(v) => write!(f, "staff rule {v} too high"),
            Self::UnknownClubFighter(i) => write!(f, "no club fighter {i}"),
            Self::UnknownStarter(a) => write!(f, "no free agent {a} among the starters"),
        }
    }
}

impl std::error::Error for SaveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(e) => Some(e),
            Self::Version(_)
            | Self::UnknownClass(_)
            | Self::StatTooHigh(_)
            | Self::CountTooHigh(_)
            | Self::EaseTooHigh(_)
            | Self::StaffRuleTooHigh(_)
            | Self::UnknownClubFighter(_)
            | Self::UnknownStarter(_) => None,
        }
    }
}

/// The game as a save of the current [`VERSION`], in JSON without indentation: it
/// would make the save 2.6 times heavier.
///
/// # Panics
/// Never: every saved type serializes to JSON.
#[must_use]
pub fn to_json(state: &GameState) -> String {
    write_json(state, None)
}

/// Like [`to_json`], with the game's `build` written beside the version, which
/// [`from_json`] ignores.
#[must_use]
pub fn to_json_of_build(state: &GameState, build: &str) -> String {
    write_json(state, Some(build))
}

fn write_json(state: &GameState, build: Option<&str>) -> String {
    let save = Save {
        version: VERSION,
        build,
        state,
    };
    serde_json::to_string(&save).expect("a game state serializes to JSON")
}

/// Reads a save of the current [`VERSION`], and opens the colosseums and rival clubs of
/// `data` it does not have, and the free agents and staff candidates it lacks.
///
/// # Errors
/// If the text is not a save of this version, or holds what would make the game panic
/// later (`check`).
pub fn from_json(text: &str, data: &DesignData) -> Result<GameState, SaveError> {
    let mut save: Value = serde_json::from_str(text).map_err(SaveError::Json)?;
    let version = save.get("version").and_then(Value::as_u64);
    if version != Some(VERSION) {
        return Err(SaveError::Version(version));
    }
    let mut state: GameState =
        serde_json::from_value(save["state"].take()).map_err(SaveError::Json)?;
    check(&state, data)?;
    state.open_world(data);
    Ok(state)
}

/// What a save damaged or edited by hand may hold that the game would panic on later:
/// a fighter of an unknown class, sent to fight; stats, counts or staff rules so high
/// that adding to them overflows; a transfer list, kept fighters or starters naming no
/// fighter. The other references between entries (rival clubs, colosseums, plots,
/// relations, the journal's fighters) are read through `get` where they are used, so a
/// wrong one is ignored instead.
fn check(state: &GameState, data: &DesignData) -> Result<(), SaveError> {
    let rivals = state.rivals.iter().flat_map(|r| &r.fighters);
    let fighters = || {
        state
            .fighters
            .iter()
            .chain(rivals.clone())
            .chain(&state.free_agents)
            .chain(state.journal.fought())
    };
    if let Some(f) = fighters().find(|f| data.class(f.class).is_none()) {
        return Err(SaveError::UnknownClass(f.class.0));
    }
    if let Some(v) = fighters()
        .flat_map(|f| [f.stats.to_array(), f.potential.to_array()])
        .flatten()
        .find(|&v| v > MAX_STAT)
    {
        return Err(SaveError::StatTooHigh(v));
    }
    let defenses = state
        .colosseums
        .iter()
        .flat_map(|c| &c.reigns)
        .map(|r| r.defenses);
    if let Some(n) = fighters()
        .flat_map(counts)
        .chain(defenses)
        .find(|&n| n > MAX_COUNT)
    {
        return Err(SaveError::CountTooHigh(n));
    }
    if let Some(&e) = fighters().flat_map(|f| &f.ease).find(|&&e| e > 100) {
        return Err(SaveError::EaseTooHigh(e));
    }
    let staffs = std::iter::once(&state.staff).chain(state.rivals.iter().map(|r| &r.staff));
    let hired = staffs.flat_map(staff_rules);
    let candidates = state
        .staff_market
        .iter()
        .flat_map(|c| person_rules(&c.person));
    if let Some((v, _)) = hired.chain(candidates).find(|&(v, max)| v > max) {
        return Err(SaveError::StaffRuleTooHigh(v));
    }
    let club = state.fighters.len();
    if let Some(&i) = state
        .transfer_list
        .iter()
        .chain(&state.kept)
        .find(|&&i| i >= club)
    {
        return Err(SaveError::UnknownClubFighter(i));
    }
    let agents = state.free_agents.len();
    if let Some(&a) = state.starters.iter().find(|&&a| a >= agents) {
        return Err(SaveError::UnknownStarter(a));
    }
    Ok(())
}

/// What [`MAX_COUNT`] bounds in `fighter`: its age, its wins, losses and draws of its
/// career and of its season, its fights on a great stage, its wins and its trainings or
/// rests in a row, and its weeks observed.
fn counts(fighter: &CareerFighter) -> [u32; 11] {
    let (r, s) = (fighter.record, fighter.season_record);
    let streak = fighter.win_streak.map_or(0, |(_, n)| n);
    let routine = fighter.routine.map_or(0, |(_, n)| n);
    [
        fighter.age,
        r.wins,
        r.losses,
        r.draws,
        s.wins,
        s.losses,
        s.draws,
        fighter.great_stages,
        streak,
        routine,
        fighter.observed_weeks,
    ]
}

/// Each number of the rules of `staff`'s members with the most it may be.
fn staff_rules(staff: &Staff) -> Vec<(u32, u32)> {
    let trainer = staff.trainer.iter().flat_map(|m| trainer_rules(&m.rules));
    let doctor = staff.doctor.iter().flat_map(|m| doctor_rules(&m.rules));
    let recruiter = staff
        .recruiter
        .iter()
        .flat_map(|m| recruiter_rules(&m.rules));
    trainer.chain(doctor).chain(recruiter).collect()
}

/// Each number of `person`'s rules with the most it may be.
fn person_rules(person: &Person) -> Vec<(u32, u32)> {
    match person {
        Person::Trainer(m) => trainer_rules(&m.rules),
        Person::Doctor(m) => doctor_rules(&m.rules),
        Person::Recruiter(m) => recruiter_rules(&m.rules),
    }
}

fn trainer_rules(r: &TrainerRules) -> Vec<(u32, u32)> {
    let c = r.coaching;
    [r.salary, r.training_cost, c.progress_percent, c.form_spared]
        .map(|v| (v, MAX_STAT))
        .to_vec()
}

fn doctor_rules(r: &DoctorRules) -> Vec<(u32, u32)> {
    let m = r.medicine;
    let numbers = [r.salary, m.care_weeks_off_percent, m.care_cost_percent];
    let mut rules = numbers.map(|v| (v, MAX_STAT)).to_vec();
    rules.push((m.after_effect_spared_percent, 100));
    rules
}

/// A recruiter's potential range is taken from the potential: at most all of it.
fn recruiter_rules(r: &RecruiterRules) -> Vec<(u32, u32)> {
    let s = &r.scouting;
    vec![
        (r.salary, MAX_STAT),
        (s.revealed_per_week, MAX_STAT),
        (s.range_width_percent, MAX_STAT),
        (s.potential_range_percent, 100),
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::LazyLock;

    use proptest::prelude::*;
    use proptest::sample::Index;

    use super::*;
    use crate::colosseum::Continent;
    use crate::economy::Wealth;
    use crate::fighter::ClassId;
    use crate::fighter::career::{Activity, Status};
    use crate::market::Move;
    use crate::state::{Decisions, next_week};

    fn data() -> DesignData {
        DesignData::load().unwrap()
    }

    /// The game of `seed` after `weeks` weeks of suggested decisions, the club's free
    /// places filled.
    fn played(seed: u64, weeks: u32, data: &DesignData) -> GameState {
        let mut state = GameState::new(seed, data);
        for _ in 0..weeks {
            let decisions = state.recruiting_decisions(data);
            next_week(&mut state, &decisions, data);
        }
        state
    }

    #[test]
    fn a_saved_game_reloads_as_it_was_and_plays_on_the_same() {
        let data = data();
        let mut state = played(7, 12, &data);
        let mut reloaded = from_json(&to_json(&state), &data).unwrap();
        assert_eq!(reloaded, state);
        // The random generator was saved where it stood.
        for _ in 0..20 {
            let a = next_week(&mut state, &Decisions::default(), &data);
            let b = next_week(&mut reloaded, &Decisions::default(), &data);
            assert_eq!(a, b);
        }
        assert_eq!(reloaded, state);
    }

    /// Watches the save's growth: 2.5 MB after ten seasons, about 0.2 MB more each
    /// season, mostly fighters no longer active (`save_size` tells what weighs most).
    #[test]
    fn ten_seasons_save_small_and_reload() {
        let data = data();
        let state = played(7, 10 * data.calendar.season_weeks(), &data);
        // The club still fights: its own fighters weigh in the save too.
        assert!(state.active_fighters() > 0);
        let json = to_json(&state);
        assert!(json.len() < 3_200_000, "{} bytes", json.len());
        assert_eq!(from_json(&json, &data).unwrap(), state);
    }

    /// The same over fifty seasons: 12.7 MB, about 0.3 MB more each season, over the ten
    /// megabytes past which the README plans to compress the save or move the fighters
    /// no longer active out of it. Ignored, too slow for the suite (twenty seconds):
    /// `cargo test -p lanista_core fifty_seasons -- --ignored`.
    #[test]
    #[ignore = "plays fifty seasons"]
    fn fifty_seasons_save_under_fifteen_megabytes_and_reload() {
        let data = data();
        let state = played(7, 50 * data.calendar.season_weeks(), &data);
        let json = to_json(&state);
        assert!(json.len() < 15_000_000, "{} bytes", json.len());
        assert_eq!(from_json(&json, &data).unwrap(), state);
    }

    #[test]
    fn the_build_is_written_and_ignored_on_load() {
        let data = data();
        let state = GameState::new(7, &data);
        let json = to_json_of_build(&state, "0.1.0 (abc1234-dirty)");
        assert!(json.starts_with(r#"{"version":1,"build":"0.1.0 (abc1234-dirty)","state""#));
        assert_eq!(from_json(&json, &data).unwrap(), state);
    }

    #[test]
    fn other_versions_are_refused() {
        let data = data();
        let save = to_json(&GameState::new(7, &data));
        let newer = save.replacen("\"version\":1", "\"version\":2", 1);
        assert!(matches!(
            from_json(&newer, &data),
            Err(SaveError::Version(Some(2)))
        ));
        let none = save.replacen("\"version\":1", "\"versio\":1", 1);
        assert!(matches!(
            from_json(&none, &data),
            Err(SaveError::Version(None))
        ));
        assert!(matches!(from_json("{", &data), Err(SaveError::Json(_))));
    }

    /// Only what the save leaves out when empty may be missing.
    #[test]
    fn a_save_without_one_of_its_fields_is_refused() {
        let (data, saves) = &*SAVES;
        for (of, field) in [
            ("/state", "name"),
            ("/state", "ludus"),
            ("/state", "journal"),
            ("/state/ludus", "owned"),
            ("/state/rivals/0", "ludus"),
            ("/state/colosseums/0", "reigns"),
            ("/state/fighters/0", "id"),
            ("/state/fighters/0", "orders"),
            ("/state/fighters/0/contract", "win_bonus"),
            ("/state/rivals/0/fighters/0", "record"),
            ("/state/journal/last/summary", "built"),
        ] {
            let mut save = saves[1].clone();
            let fields = save.pointer_mut(of).and_then(Value::as_object_mut);
            let removed = fields.and_then(|fields| fields.remove(field));
            assert!(removed.is_some(), "no {of}/{field}");
            let read = from_json(&save.to_string(), data);
            assert!(matches!(read, Err(SaveError::Json(_))), "{of}/{field}");
        }
    }

    #[test]
    fn edited_saves_cannot_break_the_game() {
        let data = data();
        let mut state = GameState::new(7, &data);
        state.fighters[0].class = ClassId(99);
        assert!(matches!(
            from_json(&to_json(&state), &data),
            Err(SaveError::UnknownClass(99))
        ));
        let mut state = GameState::new(7, &data);
        state.rivals[1].fighters[0].class = ClassId(98);
        assert!(matches!(
            from_json(&to_json(&state), &data),
            Err(SaveError::UnknownClass(98))
        ));
        let state = GameState::new(7, &data);
        let form = format!("\"form\":{}", state.fighters[0].form.value());
        let edited = to_json(&state).replacen(&form, "\"form\":250", 1);
        let reloaded = from_json(&edited, &data).unwrap();
        assert_eq!(reloaded.fighters[0].form.value(), 100);
    }

    #[test]
    fn saves_naming_no_fighter_are_refused() {
        let data = data();
        let refused = |edit: &dyn Fn(&mut GameState)| {
            let mut state = GameState::new(7, &data);
            edit(&mut state);
            from_json(&to_json(&state), &data).unwrap_err()
        };
        let err = refused(&|s| s.transfer_list.push(5));
        assert!(matches!(err, SaveError::UnknownClubFighter(5)));
        let err = refused(&|s| s.kept.push(1));
        assert!(matches!(err, SaveError::UnknownClubFighter(1)));
        let err = refused(&|s| s.starters.push(s.free_agents.len()));
        assert!(matches!(err, SaveError::UnknownStarter(a) if a > 0));
    }

    #[test]
    fn saves_with_numbers_that_would_overflow_are_refused() {
        let data = data();
        let refused = |edit: &dyn Fn(&mut GameState)| {
            let mut state = GameState::new(7, &data);
            edit(&mut state);
            from_json(&to_json(&state), &data).unwrap_err()
        };
        let err = refused(&|s| s.rivals[0].fighters[0].stats.speed = MAX_STAT + 1);
        assert!(matches!(err, SaveError::StatTooHigh(_)));
        let err = refused(&|s| s.free_agents[0].potential.hp = u32::MAX);
        assert!(matches!(err, SaveError::StatTooHigh(u32::MAX)));
        let err = refused(&|s| s.fighters[0].record.draws = MAX_COUNT + 1);
        assert!(matches!(err, SaveError::CountTooHigh(_)));
        let err = refused(&|s| s.fighters[0].age = u32::MAX);
        assert!(matches!(err, SaveError::CountTooHigh(u32::MAX)));
        let err = refused(&|s| s.fighters[0].routine = Some((Activity::Train, u32::MAX)));
        assert!(matches!(err, SaveError::CountTooHigh(u32::MAX)));
        let err = refused(&|s| s.fighters[0].ease[0] = 101);
        assert!(matches!(err, SaveError::EaseTooHigh(101)));
        let err = refused(&|s| s.staff_market.iter_mut().for_each(raise_staff_rules));
        assert!(matches!(err, SaveError::StaffRuleTooHigh(_)));
        // The highest numbers allowed play on.
        let mut state = GameState::new(7, &data);
        let fighter = &mut state.fighters[0];
        fighter.stats = fighter.stats.map(|_| MAX_STAT);
        fighter.record.wins = MAX_COUNT;
        let mut state = from_json(&to_json(&state), &data).unwrap();
        next_week(&mut state, &Decisions::default(), &data);
    }

    fn raise_staff_rules(candidate: &mut crate::staff::Candidate) {
        match &mut candidate.person {
            Person::Trainer(m) => m.rules.salary = MAX_STAT + 1,
            Person::Doctor(m) => m.rules.medicine.after_effect_spared_percent = 101,
            Person::Recruiter(m) => m.rules.scouting.potential_range_percent = 101,
        }
    }

    /// Real saves to damage, as JSON: a club just founded, its first fighter still to
    /// pick among the starters; and a club of three fighters after 17 weeks, one
    /// on the transfer list and one not for sale.
    static SAVES: LazyLock<(DesignData, [Value; 2])> = LazyLock::new(|| {
        let data = data();
        let founded = GameState::found(3, (Wealth::Rich, Continent::Asia), None, &data);
        let mut state = GameState::new(8, &data);
        let signed: Vec<Move> = (0..state.free_agents.len())
            .filter(|&a| state.free_agents[a].status == Status::Active)
            .take(2)
            .map(|a| Move::Sign(a, GameState::asked_terms(&state.free_agents[a], &data)))
            .collect();
        let mut decisions = Decisions {
            moves: signed,
            ..Decisions::default()
        };
        for _ in 0..17 {
            next_week(&mut state, &decisions, &data);
            decisions.moves = vec![Move::List(1), Move::Keep(2)];
        }
        assert_eq!(state.fighters.len(), 3);
        assert!(!state.transfer_list.is_empty() && !state.kept.is_empty());
        let json = |state: &GameState| {
            let json = to_json(state);
            assert_eq!(&from_json(&json, &data).unwrap(), state);
            serde_json::from_str(&json).unwrap()
        };
        let saves = [json(&founded), json(&state)];
        (data, saves)
    });

    /// One step of a path into a JSON value.
    #[derive(Debug, Clone)]
    enum Step {
        Item(usize),
        Field(String),
    }

    /// Every place in `value` under `path`, grouped by kind: the path with the items
    /// of lists left out, so that each field of the save is as likely to be changed,
    /// however many times it appears.
    fn places(value: &Value, path: &mut Vec<Step>, kinds: &mut BTreeMap<String, Vec<Vec<Step>>>) {
        let kind = path
            .iter()
            .map(|s| match s {
                Step::Item(_) => "[]",
                Step::Field(f) => f,
            })
            .collect::<Vec<_>>()
            .join(".");
        kinds.entry(kind).or_default().push(path.clone());
        let children: Vec<(Step, &Value)> = match value {
            Value::Array(items) => (0..).map(Step::Item).zip(items).collect(),
            Value::Object(fields) => fields
                .iter()
                .map(|(f, v)| (Step::Field(f.clone()), v))
                .collect(),
            _ => Vec::new(),
        };
        for (step, child) in children {
            path.push(step);
            places(child, path, kinds);
            path.pop();
        }
    }

    fn at<'a>(value: &'a mut Value, path: &[Step]) -> &'a mut Value {
        path.iter().fold(value, |v, s| match s {
            Step::Item(i) => &mut v[*i],
            Step::Field(f) => &mut v[f.as_str()],
        })
    }

    /// Changes `value` as a damaged or edited save might: a number to another, near
    /// or far, a list shortened, lengthened, emptied or given a number, a field
    /// removed, a text emptied, a yes made no.
    fn damage(value: &mut Value, how: Index) {
        match value {
            Value::Number(n) => {
                let n = n.as_i64().unwrap_or(0);
                let [stat, above, count, most] =
                    [MAX_STAT, MAX_STAT + 1, MAX_COUNT + 1, u32::MAX].map(i64::from);
                let numbers = [
                    0,
                    1,
                    2,
                    200,
                    999,
                    n.saturating_sub(1),
                    n.saturating_add(1),
                    n.saturating_mul(2),
                    stat,
                    above,
                    count,
                    most,
                ];
                *value = Value::from(numbers[how.index(numbers.len())]);
            }
            Value::Array(items) => match how.index(4) {
                0 if !items.is_empty() => drop(items.remove(how.index(items.len()))),
                1 if !items.is_empty() => items.push(items[how.index(items.len())].clone()),
                2 => items.clear(),
                _ => items.push(Value::from(how.index(1000))),
            },
            Value::Object(fields) if !fields.is_empty() => {
                let field = fields.keys().nth(how.index(fields.len())).cloned();
                fields.remove(&field.unwrap_or_default());
            }
            Value::String(text) => text.clear(),
            Value::Bool(yes) => *yes = !*yes,
            Value::Null | Value::Object(_) => *value = Value::from(0),
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        /// A damaged save is refused, or plays on: the game never panics on it later.
        #[test]
        fn a_damaged_save_is_refused_or_plays_on(
            save in 0..2usize,
            changes in prop::collection::vec((any::<Index>(), any::<Index>(), any::<Index>()), 1..4),
        ) {
            let (data, saves) = &*SAVES;
            let mut value = saves[save].clone();
            for (kind, place, how) in changes {
                let mut kinds = BTreeMap::new();
                places(&value["state"], &mut Vec::new(), &mut kinds);
                let paths = &kinds.values().nth(kind.index(kinds.len())).unwrap();
                let path = paths[place.index(paths.len())].clone();
                damage(at(&mut value["state"], &path), how);
            }
            if let Ok(mut state) = from_json(&value.to_string(), data) {
                for _ in 0..2 {
                    next_week(&mut state, &Decisions::default(), data);
                }
            }
        }
    }
}
