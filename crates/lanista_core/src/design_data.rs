//! Design data (classes, spells, combat rules, fighter rules, calendar, economy, colosseums, cultures,
//! statistical model) read from the RON files of `data/`.

use serde::Deserialize;

use crate::calendar::CalendarRules;
use crate::colosseum::WorldRules;
use crate::combat::{CombatRules, Range};
use crate::economy::EconomyRules;
use crate::fighter::appearance::AppearanceRules;
use crate::fighter::care::CareRules;
use crate::fighter::career::CareerRules;
use crate::fighter::equipment::{EaseRules, EquipmentRules};
use crate::fighter::fame::FameRules;
use crate::fighter::form::FormRules;
use crate::fighter::illness::IllnessRules;
use crate::fighter::injury::InjuryRules;
use crate::fighter::morale::MoraleRules;
use crate::fighter::personality::PersonalityRules;
use crate::fighter::progression::ProgressionRules;
use crate::fighter::retirement::RetirementRules;
use crate::fighter::traits::TraitRules;
use crate::fighter::{ClassId, Stats, percent_of};
use crate::learned::{ClassModels, MODELS_DIR};
use crate::learning::LearningRules;
use crate::ludus::LudusRules;
use crate::names::Culture;
use crate::stat_model::StatModels;

mod classes;
mod validate;
pub use classes::{
    AccuracyDrop, ClassData, Cost, LoadoutData, PoisonData, SpellData, Thrown, TrapData,
};

/// Everything read from `data/`. `ClassId(i)` is the class at index `i` of `classes`.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignData {
    pub classes: Vec<ClassData>,
    pub combat: CombatRules,
    pub fighter: FighterRules,
    pub calendar: CalendarRules,
    pub economy: EconomyRules,
    pub world: WorldRules,
    /// The world's cultures, from `data/names.ron`.
    pub cultures: Vec<Culture>,
    pub stat_model: StatModels,
    pub ludus: LudusRules,
    pub learning: LearningRules,
    /// Each class's learned models, in the order of `classes`, read by
    /// [`DesignData::load`] from `assets/ai/`; none from [`DesignData::from_ron`].
    pub models: Vec<ClassModels>,
}

/// Rules of the fighter's physical state, from `data/fighter.ron`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FighterRules {
    pub form: FormRules,
    pub injury: InjuryRules,
    pub illness: IllnessRules,
    pub care: CareRules,
    pub personality: PersonalityRules,
    pub traits: TraitRules,
    pub morale: MoraleRules,
    pub fame: FameRules,
    pub progression: ProgressionRules,
    pub retirement: RetirementRules,
    pub career: CareerRules,
    pub equipment: EquipmentRules,
    pub ease: EaseRules,
    pub appearance: AppearanceRules,
}

impl ClassData {
    /// Loadout `i`, or the first one if there is no such loadout.
    #[must_use]
    pub fn loadout(&self, i: usize) -> Option<&LoadoutData> {
        self.loadouts.get(i).or(self.loadouts.first())
    }

    /// A fighter's spell slots in loadout `i` (see [`ClassData::loadout`]): the class's
    /// spells, the loadout's in the second slot if it brings one, its mine spells laying
    /// its `mines_per_cast`, its shots as its weapon fires them (`LoadoutData::shot`).
    #[must_use]
    pub fn spells_in(&self, i: usize) -> Vec<SpellData> {
        let mut spells = self.spells.clone();
        if let Some(loadout) = self.loadout(i) {
            if let Some(spell) = &loadout.spell {
                spells.insert(spells.len().min(1), spell.clone());
            }
            for spell in spells.iter_mut().filter(|s| s.mine) {
                spell.blows = loadout.mines_per_cast;
            }
            spells = spells.into_iter().map(|s| loadout.shot(s)).collect();
        }
        spells
    }
}

impl LoadoutData {
    /// `stats` in this loadout: with what its off hand brings (`OffHand::stats`), its
    /// speed at `speed_percent`.
    #[must_use]
    pub fn stats(&self, stats: Stats, ambidextrous: bool, rules: &EquipmentRules) -> Stats {
        let mut stats = self.off_hand.stats(stats, ambidextrous, rules);
        stats.speed = percent_of(stats.speed, self.speed_percent);
        stats
    }

    /// `spell` as this loadout fires it: a shot, a ranged spell that hits (neither
    /// gathering, pulling nor laying a mine), with `shot_power_percent` of its power and
    /// `shot_cooldown_percent` of its cooldown, rounded up; any other spell unchanged.
    #[must_use]
    pub fn shot(&self, spell: SpellData) -> SpellData {
        if spell.range != Range::Ranged || spell.mine || spell.pulls || spell.gathers > 0 {
            return spell;
        }
        let scale = |value: u32, percent: u32| {
            u32::try_from((u64::from(value) * u64::from(percent)).div_ceil(100)).unwrap_or(u32::MAX)
        };
        SpellData {
            power: scale(spell.power, self.shot_power_percent),
            cooldown: scale(spell.cooldown, self.shot_cooldown_percent),
            ..spell
        }
    }
}

const CLASSES_FILE: &str = "data/classes.ron";
/// Images of a fighter's spritesheet: 5 animations of 4, the last one, the throw,
/// left out of the drawings of a look without it (`docs/Formats_graphiques.md`).
pub const APPEARANCE_FRAMES: usize = 20;
const COMBAT_FILE: &str = "data/combat.ron";
const FIGHTER_FILE: &str = "data/fighter.ron";
const CALENDAR_FILE: &str = "data/calendar.ron";
const ECONOMY_FILE: &str = "data/economy.ron";
const WORLD_FILE: &str = "data/world.ron";
const NAMES_FILE: &str = "data/names.ron";
/// Written by the `calibrate` tool.
pub const STAT_MODEL_FILE: &str = "data/stat_model.ron";
const LUDUS_FILE: &str = "data/ludus.ron";
const LEARNING_FILE: &str = "data/learning.ron";

/// Why the design data could not be loaded; `file` is the file at fault.
#[derive(Debug)]
pub enum LoadError {
    Io {
        file: &'static str,
        source: std::io::Error,
    },
    /// Not valid RON, or not the expected fields.
    Ron {
        file: &'static str,
        source: ron::error::SpannedError,
    },
    /// Parsed, but a value would break the game, e.g. a range whose lowest is above its highest.
    Invalid {
        file: &'static str,
        field: &'static str,
        problem: &'static str,
    },
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { file, source } => write!(f, "{file}: {source}"),
            Self::Ron { file, source } => write!(f, "{file}: {source}"),
            Self::Invalid {
                file,
                field,
                problem,
            } => write!(f, "{file}: {field}: {problem}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Ron { source, .. } => Some(source),
            Self::Invalid { .. } => None,
        }
    }
}

impl DesignData {
    /// Reads the content of `data/classes.ron`, `data/combat.ron`, `data/fighter.ron`,
    /// `data/calendar.ron`, `data/economy.ron`, `data/world.ron`, `data/names.ron` and
    /// `data/stat_model.ron`, `data/ludus.ron` and `data/learning.ron`.
    ///
    /// # Errors
    /// If a text is not valid RON or does not match the expected fields, or if a value
    /// would make the game panic later (no class, a range upside down, a chance outside 0 to 1,
    /// a season of no week, no free colosseum, a culture without names, a model's chance outside
    /// 0 to 1).
    #[expect(clippy::too_many_arguments, reason = "one text for each file of data/")]
    pub fn from_ron(
        classes: &str,
        combat: &str,
        fighter: &str,
        calendar: &str,
        economy: &str,
        world: &str,
        names: &str,
        stat_model: &str,
        ludus: &str,
        learning: &str,
    ) -> Result<Self, LoadError> {
        let mut data = Self {
            classes: ron::from_str(classes).map_err(|source| LoadError::Ron {
                file: CLASSES_FILE,
                source,
            })?,
            combat: ron::from_str(combat).map_err(|source| LoadError::Ron {
                file: COMBAT_FILE,
                source,
            })?,
            fighter: ron::from_str(fighter).map_err(|source| LoadError::Ron {
                file: FIGHTER_FILE,
                source,
            })?,
            calendar: ron::from_str(calendar).map_err(|source| LoadError::Ron {
                file: CALENDAR_FILE,
                source,
            })?,
            economy: ron::from_str(economy).map_err(|source| LoadError::Ron {
                file: ECONOMY_FILE,
                source,
            })?,
            world: ron::from_str(world).map_err(|source| LoadError::Ron {
                file: WORLD_FILE,
                source,
            })?,
            cultures: ron::from_str(names).map_err(|source| LoadError::Ron {
                file: NAMES_FILE,
                source,
            })?,
            stat_model: ron::from_str(stat_model).map_err(|source| LoadError::Ron {
                file: STAT_MODEL_FILE,
                source,
            })?,
            ludus: ron::from_str(ludus).map_err(|source| LoadError::Ron {
                file: LUDUS_FILE,
                source,
            })?,
            learning: ron::from_str(learning).map_err(|source| LoadError::Ron {
                file: LEARNING_FILE,
                source,
            })?,
            models: Vec::new(),
        };
        for loadout in data.classes.iter_mut().flat_map(|c| &mut c.loadouts) {
            let attack = data.combat.weapons.get(&loadout.weapon);
            let attack = attack.cloned().ok_or(LoadError::Invalid {
                file: CLASSES_FILE,
                field: "weapon",
                problem: "a weapon not in the weapons of data/combat.ron",
            })?;
            loadout.auto_attack = Some(loadout.shot(attack));
        }
        data.validate()?;
        if let Some(field) = data.stat_model.invalid_field() {
            return Err(LoadError::Invalid {
                file: STAT_MODEL_FILE,
                field,
                problem: "a chance outside 0 to 1, a weight not a number or an empty table",
            });
        }
        Ok(data)
    }

    /// Reads the files of `data/` at run time, so balancing needs no rebuild.
    ///
    /// # Errors
    /// If a file cannot be read, or [`DesignData::from_ron`] rejects it.
    pub fn load() -> Result<Self, LoadError> {
        let read = |file: &'static str| {
            std::fs::read_to_string(Self::path(file))
                .map_err(|source| LoadError::Io { file, source })
        };
        let mut data = Self::from_ron(
            &read(CLASSES_FILE)?,
            &read(COMBAT_FILE)?,
            &read(FIGHTER_FILE)?,
            &read(CALENDAR_FILE)?,
            &read(ECONOMY_FILE)?,
            &read(WORLD_FILE)?,
            &read(NAMES_FILE)?,
            &read(STAT_MODEL_FILE)?,
            &read(LUDUS_FILE)?,
            &read(LEARNING_FILE)?,
        )?;
        data.models = ClassModels::load(MODELS_DIR, &data);
        Ok(data)
    }

    /// Where [`DesignData::load`] reads `file`, one of the `data/` files: in the
    /// working directory (the game's folder, or the workspace root), else in the
    /// source tree, for the tests run from their crate's folder.
    #[must_use]
    pub fn path(file: &str) -> String {
        if std::path::Path::new(file).exists() {
            return file.to_owned();
        }
        format!("{}/../../{file}", env!("CARGO_MANIFEST_DIR"))
    }

    #[must_use]
    pub fn class(&self, id: ClassId) -> Option<&ClassData> {
        self.classes.get(usize::try_from(id.0).ok()?)
    }

    /// The culture `key` of `data/names.ron`.
    #[must_use]
    pub fn culture(&self, key: &str) -> Option<&Culture> {
        self.cultures.iter().find(|c| c.key == key)
    }
}

#[cfg(test)]
mod tests;
