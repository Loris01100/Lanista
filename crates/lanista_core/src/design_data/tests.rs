use super::*;
use crate::colosseum::Continent;

const CLASSES: &str = include_str!("../../../../data/classes.ron");
const COMBAT: &str = include_str!("../../../../data/combat.ron");
const FIGHTER: &str = include_str!("../../../../data/fighter.ron");
const CALENDAR: &str = include_str!("../../../../data/calendar.ron");
const ECONOMY: &str = include_str!("../../../../data/economy.ron");
const WORLD: &str = include_str!("../../../../data/world.ron");
const NAMES: &str = include_str!("../../../../data/names.ron");
const STAT_MODEL: &str = include_str!("../../../../data/stat_model.ron");
const LUDUS: &str = include_str!("../../../../data/ludus.ron");
const LEARNING: &str = include_str!("../../../../data/learning.ron");

#[test]
fn shipped_data_loads() {
    let data = DesignData::from_ron(
        CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
    )
    .unwrap();
    assert_eq!(data.classes.len(), 5);
    for class in &data.classes {
        assert_eq!(class.loadouts.len(), 2, "{}", class.key);
        for (i, loadout) in class.loadouts.iter().enumerate() {
            assert_eq!(class.spells_in(i).len(), 3, "{}", class.key);
            if let Some(spell) = &loadout.spell {
                assert_eq!(
                    class.spells_in(i)[1],
                    loadout.shot(spell.clone()),
                    "{}",
                    loadout.key
                );
            }
            let weapon = data.combat.weapons.get(&loadout.weapon).cloned();
            assert_eq!(
                loadout.auto_attack,
                weapon.map(|w| loadout.shot(w)),
                "{}",
                loadout.key
            );
        }
        assert_eq!(class.loadout(9), class.loadouts.first());
    }
    // The double dague lays two mines a cast, the dague and bouclier one.
    let mines = |loadout| data.classes[1].spells_in(loadout)[2].blows;
    assert_eq!((mines(0), mines(1)), (1, 2));
    // ... and throws faster: its off hand throws too.
    let throw = |loadout| data.classes[1].spells_in(loadout)[1].cooldown;
    assert!(throw(1) < throw(0));
    // The hunter's heavy bow shoots harder and slower than the light one, its trap
    // alike in both, and slows it down.
    let hunter = &data.classes[2];
    assert_eq!(hunter.key, "chasseur");
    let (heavy, light) = (hunter.spells_in(0), hunter.spells_in(1));
    for (h, l) in heavy.iter().zip(&light) {
        if h.mine {
            assert_eq!(h, l);
        } else {
            assert!(h.power > l.power && h.cooldown > l.cooldown, "{}", h.name);
        }
    }
    let attacks = hunter
        .loadouts
        .iter()
        .map(|l| l.auto_attack.clone().unwrap());
    let [heavy_attack, light_attack]: [SpellData; 2] =
        attacks.collect::<Vec<_>>().try_into().unwrap();
    assert!(heavy_attack.power > light_attack.power);
    assert!(hunter.loadouts[0].speed_percent < hunter.loadouts[1].speed_percent);
    assert_eq!(data.calendar.season_weeks(), 30);
    // Five continents, each with its major colosseum and one or two minor ones, one
    // of them free to enter: the safety net; Arles first, where one starts.
    let world = &data.world;
    for continent in Continent::ALL {
        let here: Vec<_> = world.colosseums_of(continent).collect();
        assert!((2..=3).contains(&here.len()), "{continent:?}");
        let first = world.colosseum(world.first_colosseum(continent)).unwrap();
        assert_eq!((first.continent, first.purses.entry_fee), (continent, 0));
    }
    assert_eq!(world.colosseums[0].key, "arles");
    assert_eq!(world.first_colosseum(Continent::Europe).0, 0);
}

/// Both of the retiarius's loadouts net and pull; the trident outranges a sword, the
/// dagger only strikes at arm's length, harder on a held target.
#[test]
fn a_retiarius_changes_its_blow_with_its_loadout() {
    let data = DesignData::from_ron(
        CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
    )
    .unwrap();
    let retiarius = &data.classes[3];
    assert_eq!(retiarius.key, "retiaire");
    let (trident, dagger) = (retiarius.spells_in(0), retiarius.spells_in(1));
    for spells in [&trident, &dagger] {
        assert!(spells[0].only_holds() && spells[2].pulls);
        assert!(spells[0].sets_up() && spells[2].sets_up() && !spells[1].sets_up());
    }
    assert_eq!((&trident[0], &trident[2]), (&dagger[0], &dagger[2]));
    let sword = &data.classes[0].spells_in(0)[1];
    assert_eq!(trident[1].damage_kind, crate::combat::DamageKind::Piercing);
    assert!(trident[1].reach > sword.reach && dagger[1].reach <= sword.reach);
    assert!(dagger[1].held_damage_percent > 0 && trident[1].held_damage_percent == 0);
}

/// Every blow of the pugilist is blunt, its weapon's included; both loadouts take both
/// hands and rush, and only their own second spell differs, stunning more than the others.
#[test]
fn a_pugilist_only_strikes_blunt_blows_and_rushes_in_both_loadouts() {
    let data = DesignData::from_ron(
        CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
    )
    .unwrap();
    let pugilist = &data.classes[4];
    assert_eq!(pugilist.key, "pugiliste");
    let (leaded, leather) = (pugilist.spells_in(0), pugilist.spells_in(1));
    for (loadout, spells) in pugilist.loadouts.iter().zip([&leaded, &leather]) {
        assert_eq!(
            loadout.off_hand,
            crate::fighter::equipment::OffHand::BothHands
        );
        let weapon = &data.combat.weapons[&loadout.weapon];
        let blunt = |s: &SpellData| s.damage_kind == crate::combat::DamageKind::Blunt;
        assert!(spells.iter().chain([weapon]).all(blunt));
        assert!(spells[2].rushes.is_some() && spells[2].stun_percent == 100);
        // A cast of the second spell stuns more than one of the first, all blows together.
        let stuns = |s: &SpellData| s.stun_percent * s.blows;
        assert!(stuns(&spells[1]) > stuns(&spells[0]));
        assert!(spells[0].stun_percent > 100);
    }
    assert_eq!((&leaded[0], &leaded[2]), (&leather[0], &leather[2]));
    assert!(leaded[1].blows == 1 && leather[1].blows > 1);
}

#[test]
fn finds_a_class_by_id() {
    let data = DesignData::from_ron(
        CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
    )
    .unwrap();
    assert_eq!(data.class(ClassId(2)), data.classes.get(2));
    assert_eq!(data.class(ClassId(5)), None);
}

#[test]
fn rejects_unknown_fields() {
    let typo = r#"[(name: "X", max_mana: 0, max_endurance: 0, mana_per_second: 0, endurance_per_second: 0, spels: [])]"#;
    assert!(matches!(
        DesignData::from_ron(
            typo, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING
        ),
        Err(LoadError::Ron {
            file: CLASSES_FILE,
            ..
        })
    ));
}

#[test]
fn rejects_a_pull_that_would_also_hit() {
    let pulling = CLASSES.replacen("power: 70,", "power: 70, pulls: true,", 1);
    let loaded = DesignData::from_ron(
        &pulling, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
    );
    assert!(matches!(
        loaded,
        Err(LoadError::Invalid { field: "pulls", .. })
    ));
}

#[test]
fn rejects_a_rush_that_would_not_strike_in_contact() {
    let load = |classes: &str| {
        DesignData::from_ron(
            classes, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
        )
    };
    let refused = |loaded: Result<DesignData, LoadError>| {
        matches!(
            loaded,
            Err(LoadError::Invalid {
                field: "rushes",
                ..
            })
        )
    };
    // The gladiator's first spell, a melee blow reaching 1 m.
    let with = |field: &str| CLASSES.replacen("power: 70,", &format!("power: 70, {field},"), 1);
    assert!(load(&with("rushes: Some(0.5)")).is_ok());
    for wrong in [
        "rushes: Some(1.0)",
        "rushes: Some(-0.5)",
        "rushes: Some(NaN)",
        "rushes: Some(0.5), mine: true",
        "rushes: Some(0.5), gathers: 1",
    ] {
        assert!(refused(load(&with(wrong))), "{wrong}");
    }
    let blow = "range: Melee,
                reach: 1.0,
                power: 70,";
    for (range, power) in [("Ranged", 70), ("Melee", 0)] {
        let rush = format!("range: {range}, reach: 1.0, power: {power}, rushes: Some(0.5),");
        let classes = CLASSES.replacen(blow, &rush, 1);
        assert_ne!(classes, CLASSES);
        assert!(refused(load(&classes)), "{rush}");
    }
}

#[test]
fn rejects_a_stun_chance_on_a_spell_that_never_stuns() {
    let piercing = "damage_kind: Piercing,";
    let harmless = CLASSES.replacen(piercing, "damage_kind: Piercing, stun_percent: 200,", 1);
    assert_ne!(harmless, CLASSES);
    let loaded = DesignData::from_ron(
        &harmless, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
    );
    assert!(matches!(
        loaded,
        Err(LoadError::Invalid {
            field: "stun_percent",
            ..
        })
    ));
}

#[test]
fn rejects_too_few_colours_for_the_clubs() {
    let (before, tunics) = FIGHTER.split_once("tunics: [").unwrap();
    let after = tunics.split_once("],").unwrap().1;
    let colourless = format!("{before}tunics: [(1, 2, 3), (4, 5, 6)],{after}");
    let read = DesignData::from_ron(
        CLASSES,
        COMBAT,
        &colourless,
        CALENDAR,
        ECONOMY,
        WORLD,
        NAMES,
        STAT_MODEL,
        LUDUS,
        LEARNING,
    );
    assert!(matches!(
        read,
        Err(LoadError::Invalid {
            field: "appearance.tunics",
            ..
        })
    ));
}

#[test]
fn rejects_values_the_game_would_panic_on() {
    let field = |classes: &str, fighter: &str| match DesignData::from_ron(
        classes, COMBAT, fighter, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
    ) {
        Err(LoadError::Invalid { field, .. }) => field,
        other => panic!("expected an invalid field, got {other:?}"),
    };
    assert_eq!(field("[]", FIGHTER), "classes");
    let unarmed = CLASSES.replacen("weapon: \"sword\"", "weapon: \"fork\"", 1);
    assert_eq!(field(&unarmed, FIGHTER), "weapon");
    let nowhere = CLASSES.replacen("area: 2.0", "area: -1.0", 1);
    assert_eq!(field(&nowhere, FIGHTER), "area");
    let unlaid = CLASSES.replacen(
        "mine: true,
                trap:",
        "trap:",
        1,
    );
    assert_eq!(field(&unlaid, FIGHTER), "trap");
    let rooted = CLASSES.replacen("speed_percent: 85", "speed_percent: 0", 1);
    assert_eq!(field(&rooted, FIGHTER), "speed_percent");
    let upside_down = FIGHTER.replacen("start_age: (20, 30)", "start_age: (30, 20)", 1);
    assert_eq!(field(CLASSES, &upside_down), "career.start_age");
    let stronger = FIGHTER.replacen(
        "off_hand_attack_percent: 85",
        "off_hand_attack_percent: 185",
        1,
    );
    assert_eq!(
        field(CLASSES, &stronger),
        "equipment.off_hand_attack_percent"
    );
    let bald = FIGHTER.replacen(r#"hair: ["short", "long"]"#, "hair: []", 1);
    assert_eq!(field(CLASSES, &bald), "appearance.hair");
    let still = FIGHTER.replacen("(-1.0, 0.0, 0.0), ", "", 1);
    assert_eq!(field(CLASSES, &still), "appearance.head_frames");
    let unknown = FIGHTER.replacen(
        r#"loadout: Some("heavy-bow")"#,
        r#"loadout: Some("sling")"#,
        1,
    );
    assert_eq!(field(CLASSES, &unknown), "appearance.classes");
    let foreign_look = FIGHTER.replacen(r#""gladiateur": ["#, r#""spartiate": ["#, 1);
    assert_eq!(field(CLASSES, &foreign_look), "appearance.classes");
    let not_a_chance = FIGHTER.replacen("worsening_chance: 0.5", "worsening_chance: 1.5", 1);
    assert_eq!(field(CLASSES, &not_a_chance), "illness.worsening_chance");
    let no_week =
        "(competition_weeks: 0, great_event_weeks: 0, off_season_weeks: 0, first_year: 680)";
    assert!(matches!(
        DesignData::from_ron(
            CLASSES, COMBAT, FIGHTER, no_week, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING
        ),
        Err(LoadError::Invalid {
            field: "season",
            ..
        })
    ));
    let upside_down = COMBAT.replacen("min_percent: 25", "min_percent: 99", 1);
    assert!(matches!(
        DesignData::from_ron(
            CLASSES,
            &upside_down,
            FIGHTER,
            CALENDAR,
            ECONOMY,
            WORLD,
            NAMES,
            STAT_MODEL,
            LUDUS,
            LEARNING
        ),
        Err(LoadError::Invalid {
            field: "accuracy",
            ..
        })
    ));
    let combat_field = |combat: &str| match DesignData::from_ron(
        CLASSES, combat, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
    ) {
        Err(LoadError::Invalid { field, .. }) => field,
        other => panic!("expected an invalid field, got {other:?}"),
    };
    let faithful = COMBAT.replacen("break_fighting: 3", "break_fighting: 1", 1);
    assert_eq!(combat_field(&faithful), "melee.pacts.break_fighting");
    let alone = COMBAT.replacen("max_fighters: 20", "max_fighters: 1", 1);
    assert_eq!(combat_field(&alone), "melee.max_fighters");
    let stuck = COMBAT.replacen("speed_percent: 70", "speed_percent: 0", 1);
    assert_eq!(combat_field(&stuck), "arenas");
    let tiny = COMBAT.replacen("height: 6.0,", "height: 3.0,", 1);
    assert_eq!(combat_field(&tiny), "arenas");
    let against_the_wall = COMBAT.replacen("(x: 10.0, y: 4.0,", "(x: 10.0, y: 1.5,", 1);
    assert_eq!(combat_field(&against_the_wall), "arenas");
    let no_way_out = COMBAT.replacen("door: (x: 4.0, y: 0.0)", "door: (x: 4.0, y: 3.0)", 1);
    assert_eq!(combat_field(&no_way_out), "arenas");
    let through = COMBAT.replacen(
        "defense_ignored_percent: 50",
        "defense_ignored_percent: 101",
        1,
    );
    assert_eq!(combat_field(&through), "pierce.defense_ignored_percent");
}

#[test]
fn rejects_a_world_the_game_could_not_play() {
    let not_free = WORLD.replacen("entry_fee: 0", "entry_fee: 5", 1);
    assert!(matches!(
        DesignData::from_ron(
            CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, &not_free, NAMES, STAT_MODEL, LUDUS,
            LEARNING
        ),
        Err(LoadError::Invalid {
            field: "colosseums",
            ..
        })
    ));
    let world_field = |world: &str, names: &str| match DesignData::from_ron(
        CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, world, names, STAT_MODEL, LUDUS, LEARNING,
    ) {
        Err(LoadError::Invalid { field, .. }) => field,
        other => panic!("expected an invalid field, got {other:?}"),
    };
    let unknown = WORLD.replacen(r#"(2, "oceanie")"#, r#"(2, "atlantide")"#, 1);
    assert_eq!(world_field(&unknown, NAMES), "clubs.cultures");
    let nameless = NAMES.replacen(r#"clubs: ["whare", "pa"]"#, "clubs: []", 1);
    assert_eq!(world_field(WORLD, &nameless), "cultures");
    let empty = WORLD.replacen("count: 40", "count: 0", 1);
    assert_eq!(world_field(&empty, NAMES), "clubs.count");
    let crowded = WORLD.replacen("max: 100", "max: 39", 1);
    assert_eq!(world_field(&crowded, NAMES), "clubs.max");
    let barren = WORLD.replacen(", Oceania: Kelp", "", 1);
    assert_eq!(world_field(&barren, NAMES), "elements");
    let doomed = WORLD.replacen("ruined_seasons: 2", "ruined_seasons: 0", 1);
    assert_eq!(world_field(&doomed, NAMES), "clubs.ruined_seasons");
    let muddled = WORLD.replacen("tense: (from: -59", "tense: (from: 30", 1);
    assert_eq!(world_field(&muddled, NAMES), "relations.standings");
    let free = WORLD.replacen("price_percent: 85", "price_percent: 0", 1);
    assert_eq!(world_field(&free, NAMES), "relations.standings");
    // Oceania's clubs with no culture of their own, or no free colosseum.
    let uprooted = NAMES.replacen("continent: Oceania", "continent: Europe", 1);
    assert_eq!(world_field(WORLD, &uprooted), "clubs.cultures");
    let dear = ["nan_madol", "rapa_nui"]
        .iter()
        .fold(WORLD.to_owned(), |world, key| {
            let free = format!(
                r#"key: "{key}",
            continent: Oceania,
            arena: Sand,
            prestige: 1,
            residents: 8,
            purses: (entry_fee: 0"#
            );
            world.replacen(&free, &free.replace("entry_fee: 0", "entry_fee: 5"), 1)
        });
    assert_ne!(dear, WORLD);
    assert_eq!(world_field(&dear, NAMES), "colosseums");
    let nowhere = WORLD.replacen("(1, Oceania)", "(0, Oceania)", 1);
    assert!(
        DesignData::from_ron(
            CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, &nowhere, &uprooted, STAT_MODEL, LUDUS,
            LEARNING,
        )
        .is_ok()
    );
}

#[test]
fn shipped_form_rules_triple_risk_at_form_0() {
    let data = DesignData::from_ron(
        CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS, LEARNING,
    )
    .unwrap();
    assert!((data.fighter.form.risk_factor - 2.0).abs() < f64::EPSILON);
}

#[test]
fn rejects_a_ludus_the_game_could_not_play() {
    let field = |ludus: &str| match DesignData::from_ron(
        CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, ludus, LEARNING,
    ) {
        Err(LoadError::Invalid { field, .. }) => field,
        other => panic!("expected an invalid field, got {other:?}"),
    };
    assert_eq!(field(&LUDUS.replacen("start: 4", "start: 12", 1)), "start");
    let generous = LUDUS.replacen("[100, 60, 30]", "[100, 160, 30]", 1);
    assert_eq!(field(&generous), "copy_percents");
    let orphan = LUDUS.replacen(r#"family: "soins""#, r#"family: "forge""#, 1);
    assert_eq!(field(&orphan), "buildings");
}

#[test]
fn rejects_reward_weights_negative_or_not_a_number() {
    let invalid = |learning: &str| {
        matches!(
            DesignData::from_ron(
                CLASSES, COMBAT, FIGHTER, CALENDAR, ECONOMY, WORLD, NAMES, STAT_MODEL, LUDUS,
                learning,
            ),
            Err(LoadError::Invalid {
                file: LEARNING_FILE,
                ..
            })
        )
    };
    assert!(invalid(&LEARNING.replacen("win: 1.0", "win: -1.0", 1)));
    assert!(invalid(&LEARNING.replacen("damage: 1.0", "damage: NaN", 1)));
    assert!(!invalid(LEARNING));
}
