//! The checks [`DesignData::from_ron`] runs: values the game would panic on or could
//! not play with are load errors, not bugs found later.

use super::{
    APPEARANCE_FRAMES, CALENDAR_FILE, CLASSES_FILE, COMBAT_FILE, ClassData, DesignData,
    ECONOMY_FILE, FIGHTER_FILE, LEARNING_FILE, LUDUS_FILE, LoadError, NAMES_FILE, WORLD_FILE,
};
use crate::colosseum::Continent;
use crate::combat::{ArenaKind, ArenaLayout, Pillar, RADIUS, Range};
use crate::design_data::SpellData;
use crate::economy::Wealth;
use crate::fighter::appearance::LayerRule;
use crate::melee::MeleeRules;
use crate::names::Culture;
use crate::relations::{MAX_SCORE, Standing};

impl DesignData {
    /// Rejects the values the rest of the game would panic on.
    pub(super) fn validate(&self) -> Result<(), LoadError> {
        if self.classes.is_empty() {
            return Err(LoadError::Invalid {
                file: CLASSES_FILE,
                field: "classes",
                problem: "no class",
            });
        }
        if self.economy.max_fighters == 0 {
            return Err(LoadError::Invalid {
                file: ECONOMY_FILE,
                field: "max_fighters",
                problem: "a club of no fighter",
            });
        }
        self.validate_world()?;
        self.validate_relations()?;
        self.validate_melee_prizes()?;
        let market = &self.economy.market;
        if market.max_free_agents < market.min_free_agents {
            return Err(LoadError::Invalid {
                file: ECONOMY_FILE,
                field: "market",
                problem: "fewer free agents at most than at least",
            });
        }
        if self.calendar.season_weeks() == 0 {
            return Err(LoadError::Invalid {
                file: CALENDAR_FILE,
                field: "season",
                problem: "no week",
            });
        }
        self.validate_combat()?;
        self.validate_ludus()?;
        if !self.learning.is_valid() {
            return Err(LoadError::Invalid {
                file: LEARNING_FILE,
                field: "learning",
                problem: "a weight negative or not a number",
            });
        }
        self.validate_fighter()
    }

    /// A ludus with plots, shares of copies from 0 to 100 %, buildings of known families.
    fn validate_ludus(&self) -> Result<(), LoadError> {
        let invalid = |field, problem| LoadError::Invalid {
            file: LUDUS_FILE,
            field,
            problem,
        };
        let ludus = &self.ludus;
        if ludus.start >= ludus.columns * ludus.rows {
            return Err(invalid("start", "a starting plot outside the plan"));
        }
        if ludus.copy_percents.iter().any(|&p| p > 100) {
            return Err(invalid("copy_percents", "a share above 100 %"));
        }
        let known = |key: &String| ludus.families.iter().any(|f| &f.key == key);
        if !ludus.buildings.iter().all(|b| known(&b.family)) {
            return Err(invalid("buildings", "a family not in families"));
        }
        for wealth in Wealth::ALL {
            let plan = ludus.rival_plans.get(wealth);
            for key in plan {
                if !ludus.buildings.iter().any(|b| &b.key == key) {
                    return Err(invalid("rival_plans", "a building not in buildings"));
                }
                if plan.iter().filter(|&k| k == key).count() > ludus.copy_percents.len() {
                    return Err(invalid("rival_plans", "more copies than copy_percents"));
                }
            }
        }
        Ok(())
    }

    /// The world's colosseums and clubs, and the cultures that name them.
    /// The standings run from the highest down to −100, each with a price.
    fn validate_relations(&self) -> Result<(), LoadError> {
        let invalid = |problem| LoadError::Invalid {
            file: WORLD_FILE,
            field: "relations.standings",
            problem,
        };
        let standings = &self.world.relations.standings;
        let froms = Standing::ALL.map(|s| standings.get(s).from);
        if froms.windows(2).any(|w| w[0] <= w[1]) || froms[4] > -MAX_SCORE {
            return Err(invalid("not from the highest down to -100"));
        }
        if Standing::ALL
            .iter()
            .any(|&s| standings.get(s).price_percent == 0)
        {
            return Err(invalid("a price of nothing"));
        }
        if self.world.relations.rivalry.ends_from < standings.tense.from {
            return Err(invalid("a rivalry ending among the rival scores"));
        }
        Ok(())
    }

    /// The last paid place of a melee pays each colosseum's entry fee, the journey apart.
    fn validate_melee_prizes(&self) -> Result<(), LoadError> {
        let paid = (usize::MAX, self.combat.melee.paid_places);
        let last_paid = |c: &crate::colosseum::ColosseumData| c.purses.melee_receipts(paid.1, paid);
        if self
            .world
            .colosseums
            .iter()
            .any(|c| last_paid(c) < c.purses.entry_fee)
        {
            return Err(LoadError::Invalid {
                file: WORLD_FILE,
                field: "melee_prize",
                problem: "a last paid place of a melee that does not pay the entry fee",
            });
        }
        Ok(())
    }

    fn validate_world(&self) -> Result<(), LoadError> {
        let world = |field, problem| LoadError::Invalid {
            file: WORLD_FILE,
            field,
            problem,
        };
        let clubs = &self.world.clubs;
        let homes: Vec<Continent> = clubs
            .continents
            .iter()
            .filter(|(w, _)| *w > 0)
            .map(|&(_, c)| c)
            .collect();
        let free_at = |home: Continent| {
            self.world
                .colosseums
                .iter()
                .any(|c| c.continent == home && c.purses.entry_fee == 0)
        };
        if !homes.iter().all(|&home| free_at(home)) {
            return Err(world(
                "colosseums",
                "a continent of clubs without a colosseum free to enter",
            ));
        }
        if self.world.colosseums.iter().any(|c| c.residents == 0) {
            return Err(world("residents", "a colosseum without opponents"));
        }
        if clubs.count == 0 {
            return Err(world("clubs.count", "no rival club to own the residents"));
        }
        if clubs.max < clubs.count {
            return Err(world(
                "clubs.max",
                "fewer than the clubs the world opens with",
            ));
        }
        if clubs.ruined_seasons == 0 {
            return Err(world(
                "clubs.ruined_seasons",
                "clubs closed before being ruined",
            ));
        }
        let weighed = |weights: &mut dyn Iterator<Item = u32>| weights.sum::<u32>() > 0;
        if !weighed(&mut clubs.profiles.iter().map(|(w, _)| *w)) {
            return Err(world("clubs.profiles", "no weight"));
        }
        if !weighed(&mut clubs.wealth.iter().map(|(w, _)| *w)) {
            return Err(world("clubs.wealth", "no weight"));
        }
        if homes.is_empty() {
            return Err(world("clubs.continents", "no weight"));
        }
        if clubs
            .cultures
            .iter()
            .any(|(_, key)| self.culture(key).is_none())
        {
            return Err(world(
                "clubs.cultures",
                "a culture missing from data/names.ron",
            ));
        }
        let cultured = |home: Continent| {
            clubs
                .cultures
                .iter()
                .any(|(w, key)| *w > 0 && self.culture(key).is_some_and(|c| c.continent == home))
        };
        if !homes.iter().all(|&home| cultured(home)) {
            return Err(world(
                "clubs.cultures",
                "a continent of clubs without a culture",
            ));
        }
        let unnamed =
            |c: &Culture| c.names.is_empty() || c.clubs.is_empty() || c.fighters.is_empty();
        if self.cultures.iter().any(unnamed) {
            return Err(LoadError::Invalid {
                file: NAMES_FILE,
                field: "cultures",
                problem: "no name, pattern or fighter's name",
            });
        }
        if self.world.roster.max < self.world.roster.wanted {
            return Err(world("roster", "fewer places than fighters wanted"));
        }
        if !Continent::ALL
            .iter()
            .all(|c| self.world.elements.contains_key(c))
        {
            return Err(world("elements", "a continent without an element"));
        }
        Ok(())
    }

    fn validate_appearance(&self) -> Result<(), LoadError> {
        let looks = &self.fighter.appearance;
        let empty = [
            ("appearance.hair", looks.hair.is_empty()),
            ("appearance.skins", looks.skins.is_empty()),
            ("appearance.hair_tints", looks.hair_tints.is_empty()),
        ];
        if let Some(&(field, _)) = empty.iter().find(|(_, empty)| *empty) {
            return Err(LoadError::Invalid {
                file: FIGHTER_FILE,
                field,
                problem: "empty",
            });
        }
        // Undyed cloth, the player's colour and one at least for the rival clubs.
        if looks.tunics.len() < 3 {
            return Err(LoadError::Invalid {
                file: FIGHTER_FILE,
                field: "appearance.tunics",
                problem: "fewer than three",
            });
        }
        if looks.layers.is_empty() || looks.classes.values().any(Vec::is_empty) {
            return Err(LoadError::Invalid {
                file: FIGHTER_FILE,
                field: "appearance.layers",
                problem: "a look without layers",
            });
        }
        let is_class = |key: &String| self.classes.iter().any(|c| &c.key == key);
        if !looks.classes.keys().all(is_class) {
            return Err(LoadError::Invalid {
                file: FIGHTER_FILE,
                field: "appearance.classes",
                problem: "not the key of a class",
            });
        }
        let loadouts_known = |(key, layers): (&String, &Vec<LayerRule>)| {
            let class = self.classes.iter().find(|c| &c.key == key);
            layers
                .iter()
                .filter_map(|l| l.loadout.as_ref())
                .all(|loadout| class.is_some_and(|c| c.loadouts.iter().any(|l| &l.key == loadout)))
        };
        if !looks.classes.iter().all(loadouts_known) {
            return Err(LoadError::Invalid {
                file: FIGHTER_FILE,
                field: "appearance.classes",
                problem: "a layer's loadout not one of its class",
            });
        }
        if looks.head_frames.len() != APPEARANCE_FRAMES {
            return Err(LoadError::Invalid {
                file: FIGHTER_FILE,
                field: "appearance.head_frames",
                problem: "not one for each of the spritesheet's 20 images",
            });
        }
        Ok(())
    }

    fn validate_fighter(&self) -> Result<(), LoadError> {
        self.validate_appearance()?;
        let rules = &self.fighter;
        let equipment = &rules.equipment;
        // A refused armour, a second weapon or a loadout one is not at ease with must not
        // make the fighter stronger.
        for (field, percent) in [
            ("ease.malus_percent", rules.ease.malus_percent),
            (
                "equipment.off_hand_attack_percent",
                equipment.off_hand_attack_percent,
            ),
            (
                "equipment.armourless_defense_percent",
                equipment.armourless_defense_percent,
            ),
        ] {
            if percent > 100 {
                return Err(LoadError::Invalid {
                    file: FIGHTER_FILE,
                    field,
                    problem: "above 100",
                });
            }
        }
        let ranges = [
            ("career.start_age", rules.career.start_age),
            (
                "injury.healing_weeks.light",
                rules.injury.healing_weeks.light,
            ),
            (
                "injury.healing_weeks.medium",
                rules.injury.healing_weeks.medium,
            ),
            (
                "injury.healing_weeks.severe",
                rules.injury.healing_weeks.severe,
            ),
            ("illness.weeks.mild", rules.illness.weeks.mild),
            ("illness.weeks.moderate", rules.illness.weeks.moderate),
            ("illness.weeks.severe", rules.illness.weeks.severe),
            ("illness.worsening_weeks", rules.illness.worsening_weeks),
            (
                "progression.potential_headroom_percent",
                rules.progression.potential_headroom_percent,
            ),
        ];
        let chances = [
            ("injury.chance_per_fight", rules.injury.chance_per_fight),
            ("illness.chance_per_week", rules.illness.chance_per_week),
            ("illness.worsening_chance", rules.illness.worsening_chance),
            (
                "injury.fatal_blow_survival",
                rules.injury.fatal_blow_survival,
            ),
            ("injury.stun_wound_chance", rules.injury.stun_wound_chance),
        ];
        let invalid = |field, problem| LoadError::Invalid {
            file: FIGHTER_FILE,
            field,
            problem,
        };
        if let Some(&(field, _)) = ranges.iter().find(|(_, (min, max))| min > max) {
            return Err(invalid(field, "lowest above highest"));
        }
        if let Some(&(field, _)) = chances
            .iter()
            .find(|(_, chance)| !(0.0..=1.0).contains(chance))
        {
            return Err(invalid(field, "not a chance from 0 to 1"));
        }
        // A negative factor would turn a tired fighter's chances negative.
        if rules.form.risk_factor.is_nan() || rules.form.risk_factor < 0.0 {
            return Err(invalid("form.risk_factor", "below 0"));
        }
        Ok(())
    }

    fn validate_combat(&self) -> Result<(), LoadError> {
        let accuracy = &self.combat.accuracy;
        if accuracy.min_percent > accuracy.max_percent {
            return Err(LoadError::Invalid {
                file: COMBAT_FILE,
                field: "accuracy",
                problem: "lowest above highest",
            });
        }
        let (cut, hits) = (&self.combat.cut, &self.combat.hits);
        if hits.arm.saturating_add(hits.leg) == 0 {
            return Err(LoadError::Invalid {
                file: COMBAT_FILE,
                field: "hits",
                problem: "no limb to sever",
            });
        }
        if cut.fatal_head_percent > 100 {
            return Err(LoadError::Invalid {
                file: COMBAT_FILE,
                field: "cut.fatal_head_percent",
                problem: "above 100",
            });
        }
        if self.combat.pierce.defense_ignored_percent > 100 {
            return Err(LoadError::Invalid {
                file: COMBAT_FILE,
                field: "pierce.defense_ignored_percent",
                problem: "above 100",
            });
        }
        if let Some((field, problem)) = melee_problem(&self.combat.melee) {
            return Err(LoadError::Invalid {
                file: COMBAT_FILE,
                field,
                problem,
            });
        }
        if let Some((field, problem)) = self.classes.iter().find_map(class_problem) {
            return Err(LoadError::Invalid {
                file: CLASSES_FILE,
                field,
                problem,
            });
        }
        for kind in ArenaKind::ALL {
            if let Some(problem) = layout_problem(self.combat.arenas.get(kind)) {
                return Err(LoadError::Invalid {
                    file: COMBAT_FILE,
                    field: "arenas",
                    problem,
                });
            }
        }
        Ok(())
    }
}

/// The field and the problem of melee rules that would break a melee: fewer than two
/// fighters, no room or time, a chance above 100, or pacts kept by the last two, who
/// would then never fight.
fn melee_problem(rules: &MeleeRules) -> Option<(&'static str, &'static str)> {
    let pacts = &rules.pacts;
    if rules.max_fighters < 2 {
        Some(("melee.max_fighters", "below 2"))
    } else if rules.square_meters_per_fighter.is_nan() || rules.square_meters_per_fighter <= 0.0 {
        Some(("melee.square_meters_per_fighter", "not above 0"))
    } else if rules.max_ticks == 0 {
        Some(("melee.max_ticks", "0"))
    } else if pacts.distance.is_nan() {
        Some(("melee.pacts.distance", "not a number"))
    } else if [
        pacts.form_percent_most_timid,
        pacts.form_percent_boldest,
        pacts.betrayal_percent_boldest,
    ]
    .iter()
    .any(|&p| p > 100)
    {
        Some(("melee.pacts", "a chance above 100"))
    } else if pacts.break_fighting < 2 {
        Some(("melee.pacts.break_fighting", "below 2"))
    } else if rules.elimination.every_ticks == 0 {
        Some(("melee.elimination.every_ticks", "0"))
    } else if rules.elimination.final_fighters < 1 {
        Some(("melee.elimination.final_fighters", "below 1"))
    } else {
        None
    }
}

/// The field and the problem of a class that would break fights: a loadout of no speed,
/// a spell's area not a number or below 0, a trap on a spell that lays no mine, a
/// pull that would also hit, gather or lay a mine, a rush that would not strike in melee
/// farther than it stops (`rush_problem`), or a stun chance changed on a spell
/// that never stuns.
fn class_problem(class: &ClassData) -> Option<(&'static str, &'static str)> {
    let spells = class
        .spells
        .iter()
        .chain(class.loadouts.iter().filter_map(|l| l.spell.as_ref()));
    if class.loadouts.iter().any(|l| l.speed_percent == 0) {
        return Some(("speed_percent", "0"));
    }
    for spell in spells {
        if spell.area.is_nan() || spell.area < 0.0 {
            return Some(("area", "not a number or below 0"));
        }
        if spell.trap.is_some() && !spell.mine {
            return Some(("trap", "on a spell that lays no mine"));
        }
        if spell.pulls && (spell.power > 0 || spell.mine || spell.gathers > 0) {
            return Some(("pulls", "on a spell with a power, a mine or a gathering"));
        }
        if let Some(problem) = rush_problem(spell) {
            return Some(("rushes", problem));
        }
        if spell.stun_percent != 100 && !spell.may_stun() {
            return Some(("stun_percent", "on a spell that never stuns"));
        }
    }
    None
}

/// What is wrong with a spell that carries its caster to its target
/// (`SpellData::rushes`); nothing for one cast in place.
fn rush_problem(spell: &SpellData) -> Option<&'static str> {
    let stop = spell.rushes?;
    if !(0.0..spell.reach).contains(&stop) {
        return Some("not a distance under the spell's reach");
    }
    let strikes = spell.range == Range::Melee && spell.power > 0;
    (!strikes || spell.mine || spell.gathers > 0).then_some("on a spell that strikes no melee blow")
}

/// What would break fights on `layout`: a floor too small for two fighters, no speed,
/// or a pillar that is not round or leaves no way between it and a wall.
fn layout_problem(layout: &ArenaLayout) -> Option<&'static str> {
    // Two fighters side by side, with room to move.
    let least = 8.0 * RADIUS;
    if layout.width.is_nan() || layout.height.is_nan() {
        return Some("a size not a number");
    }
    if layout.width < least || layout.height < least {
        return Some("a floor smaller than 4 m");
    }
    if layout.speed_percent == 0 {
        return Some("a speed percent of 0");
    }
    let gap = 2.0 * RADIUS;
    let walled_in = |p: &Pillar| {
        !(p.radius > 0.0
            && p.x - p.radius >= gap
            && p.x + p.radius <= layout.width - gap
            && p.y - p.radius >= gap
            && p.y + p.radius <= layout.height - gap)
    };
    if layout.pillars.iter().any(walled_in) {
        return Some("a pillar without radius or less than a fighter's width from a wall");
    }
    let door = layout.door;
    let inside = (0.0..=layout.width).contains(&door.x) && (0.0..=layout.height).contains(&door.y);
    let on_wall = [
        door.x,
        layout.width - door.x,
        door.y,
        layout.height - door.y,
    ]
    .iter()
    .any(|&d| d.abs() < 1e-9);
    (!inside || !on_wall).then_some("a door off the walls")
}
