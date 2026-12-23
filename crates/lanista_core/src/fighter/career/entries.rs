//! A roster saved with its moved entries as their class, status and new place alone
//! (`#[serde(with = "entries")]`), which keeps the saves from swelling with the copies
//! of fighters living on elsewhere.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{CareerFighter, Status};
use crate::colosseum::Contender;
use crate::fighter::ClassId;
use crate::names::FighterName;

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Entry<F> {
    Moved {
        class: ClassId,
        #[serde(default)]
        name: FighterName,
        #[serde(default)]
        culture: String,
        status: Status,
        moved_to: Contender,
    },
    Here(F),
}

/// # Errors
/// If the serializer fails.
pub fn serialize<S: Serializer>(
    fighters: &[CareerFighter],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(fighters.iter().map(|f| match f.moved_to {
        Some(moved_to) => Entry::Moved {
            class: f.class,
            name: f.name.clone(),
            culture: f.culture.clone(),
            status: f.status,
            moved_to,
        },
        None => Entry::Here(f),
    }))
}

/// # Errors
/// If an entry is neither a moved one nor a fighter.
pub fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<CareerFighter>, D::Error> {
    let entries = Vec::<Entry<CareerFighter>>::deserialize(deserializer)?;
    Ok(entries
        .into_iter()
        .map(|entry| match entry {
            Entry::Moved {
                class,
                name,
                culture,
                status,
                moved_to,
            } => CareerFighter {
                name,
                culture,
                ..CareerFighter::moved_entry(class, status, moved_to)
            },
            Entry::Here(fighter) => fighter,
        })
        .collect())
}
