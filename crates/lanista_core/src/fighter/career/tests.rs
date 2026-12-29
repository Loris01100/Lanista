use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::*;
use crate::colosseum::ColosseumId;
use crate::combat::{ArenaKind, Element, Floor, Vec2};
use crate::design_data::DesignData;
use crate::duel::{STATS, play};
use crate::fighter::equipment::Refused;
use crate::fighter::fame::{Fame, FightResult};
use crate::fighter::form::{Form, FormEvent};
use crate::fighter::injury::{Injury, Location, Severity, Side, severed_limb_wound};
use crate::fighter::melee::melee_start;
use crate::fighter::morale::Morale;
use crate::fighter::personality::{Personality, Temperament};
use crate::fighter::traits::Trait;
use crate::fighter::{ClassId, FighterId, Stats, percent_of};
use crate::log::Report;
use crate::names::FighterName;
use crate::relations::{Club, MAX_SCORE};
use crate::staff::{Coaching, Medicine, StaffEffects};
use crate::stat_model::Ending;

fn data() -> DesignData {
    DesignData::load().unwrap()
}

/// A random fighter, without traits: they would change what its weeks do.
fn fighter(seed: u64) -> CareerFighter {
    CareerFighter {
        traits: Vec::new(),
        ..CareerFighter::random(&mut ChaCha8Rng::seed_from_u64(seed), &data())
    }
}

fn plan(activity: Activity) -> WeekPlan {
    WeekPlan {
        activity,
        care: false,
        refused: Refused::NONE,
        loadout: 0,
        focus: None,
    }
}

#[test]
fn generated_fighters_are_reproducible_and_within_rules() {
    assert_eq!(fighter(7), fighter(7));
    assert_ne!(fighter(7), fighter(8));
    let f = fighter(7);
    assert!((20..=30).contains(&f.age));
    for ((stat, standard), cap) in f
        .stats
        .to_array()
        .into_iter()
        .zip(STATS.to_array())
        .zip(f.potential.to_array())
    {
        assert!(stat * 100 >= standard * 80 && stat * 100 <= standard * 120);
        assert!(cap >= stat);
    }
}

#[test]
fn rest_restores_form_and_training_costs_some() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(0);
    let mut f = fighter(7);
    f.form = Form::new(50);
    f.play_week(
        plan(Activity::Rest),
        None,
        StaffEffects::default(),
        &mut rng,
        &data,
    )
    .unwrap();
    assert_eq!(f.form.value(), 65);
    f.play_week(
        plan(Activity::Train),
        None,
        StaffEffects::default(),
        &mut rng,
        &data,
    )
    .unwrap();
    assert_eq!(f.form.value(), 60);
}

/// Fighter 7, balanced, at form 80 and neutral morale, with `traits` alone.
fn with_traits(traits: &[Trait]) -> CareerFighter {
    CareerFighter {
        personality: Personality::neutral(),
        traits: traits.to_vec(),
        form: Form::new(80),
        ..fighter(7)
    }
}

fn week(f: &mut CareerFighter, activity: Activity, data: &DesignData) {
    let mut rng = ChaCha8Rng::seed_from_u64(0);
    f.play_week(
        plan(activity),
        None,
        StaffEffects::default(),
        &mut rng,
        data,
    )
    .unwrap();
}

#[test]
fn the_workaholic_sulks_at_rest_and_the_nonchalant_at_training() {
    let data = data();
    let rules = &data.fighter.traits;
    let neutral = Morale::NEUTRAL;
    let mut workaholic = with_traits(&[Trait::Workaholic]);
    week(&mut workaholic, Activity::Rest, &data);
    assert_eq!(
        workaholic.morale.value(),
        neutral - rules.workaholic.rest_morale
    );
    let mut nonchalant = with_traits(&[Trait::Nonchalant]);
    week(&mut nonchalant, Activity::Rest, &data);
    assert_eq!(
        nonchalant.morale.value(),
        neutral + rules.nonchalant.rest_morale
    );
    let mut plain = with_traits(&[]);
    let mut nonchalant = with_traits(&[Trait::Nonchalant]);
    week(&mut plain, Activity::Train, &data);
    week(&mut nonchalant, Activity::Train, &data);
    assert_eq!(plain.morale.value(), neutral);
    assert_eq!(
        nonchalant.morale.value(),
        neutral - rules.nonchalant.training_morale
    );
    let cost = |f: &CareerFighter| 80 - f.form.value();
    assert_eq!(
        cost(&nonchalant),
        percent_of(cost(&plain), rules.nonchalant.training_form_percent)
    );
}

#[test]
fn the_workaholic_gains_more_from_training() {
    let data = data();
    let trained = |traits: &[Trait]| {
        let mut f = with_traits(traits);
        f.age = 20;
        f.potential = f.stats.map(|v| v * 2);
        let mut rng = ChaCha8Rng::seed_from_u64(0);
        for _ in 0..100 {
            f.form = Form::full();
            f.morale = Morale::neutral();
            // Never long enough in a row to turn workaholic.
            f.routine = None;
            let staff = StaffEffects::default();
            f.play_week(plan(Activity::Train), None, staff, &mut rng, &data);
        }
        f.stats.to_array().iter().sum::<u32>()
    };
    assert!(trained(&[Trait::Workaholic]) > trained(&[]));
}

#[test]
fn the_vain_likes_great_stages_and_scorns_small_ones() {
    let rules = &data().fighter;
    let vain = &rules.traits.vain;
    let staged = |prestige, title| {
        let mut f = with_traits(&[Trait::Vain]);
        f.on_stage(prestige, title, rules);
        f.morale.value()
    };
    let neutral = Morale::NEUTRAL;
    assert_eq!(
        staged(vain.great_prestige, false),
        neutral + vain.great_morale
    );
    assert_eq!(
        staged(vain.small_prestige, true),
        neutral + vain.great_morale
    );
    assert_eq!(
        staged(vain.small_prestige, false),
        neutral - vain.small_morale
    );
    assert_eq!(staged(vain.small_prestige + 1, false), neutral);
    let mut plain = with_traits(&[]);
    plain.on_stage(vain.small_prestige, false, rules);
    assert_eq!(plain.morale.value(), neutral);
}

fn named(traits: &[Trait], id: u64, name: &str) -> CareerFighter {
    CareerFighter {
        id,
        name: FighterName {
            name: name.into(),
            number: 0,
        },
        ..with_traits(traits)
    }
}

/// Its HP in a duel against `opponent` on `kind`'s floor.
fn hp_against(f: &CareerFighter, opponent: &CareerFighter, kind: ArenaKind) -> u32 {
    let at = (FighterId(0), Refused::NONE, kind);
    f.duel_fighter(opponent, at, &data(), Vec2::new(0.0, 0.0))
        .stats
        .hp
}

#[test]
fn the_spiteful_fights_harder_against_who_beat_it_until_it_wins() {
    let mut spiteful = named(&[Trait::Spiteful], 1, "Flamma");
    let winner = named(&[], 2, "Spiculus");
    // The same name, borne by another.
    let other = named(&[], 3, "Spiculus");
    let sand = ArenaKind::Sand;
    let before = hp_against(&spiteful, &winner, sand);
    spiteful.remember(&winner, sand, FightResult::Lost, &data().fighter);
    spiteful.remember(&winner, sand, FightResult::GaveUp, &data().fighter);
    assert_eq!(spiteful.grudges, vec![(winner.id, winner.name.clone())]);
    assert!(hp_against(&spiteful, &winner, sand) > before);
    assert_eq!(hp_against(&spiteful, &other, sand), before);
    spiteful.remember(&winner, sand, FightResult::Won, &data().fighter);
    assert_eq!(spiteful.grudges, []);
    let mut plain = named(&[], 1, "Flamma");
    plain.remember(&winner, sand, FightResult::Lost, &data().fighter);
    assert_eq!(plain.grudges, []);
}

#[test]
fn the_superstitious_keeps_the_floor_of_its_first_win_and_hates_new_loadouts() {
    let mut f = named(&[Trait::Superstitious], 1, "Flamma");
    let opponent = named(&[], 2, "Spiculus");
    let (pillars, sand) = (ArenaKind::Pillars, ArenaKind::Sand);
    f.remember(&opponent, sand, FightResult::Lost, &data().fighter);
    assert_eq!(f.lucky_floor, None);
    f.remember(&opponent, pillars, FightResult::Won, &data().fighter);
    f.remember(&opponent, sand, FightResult::Won, &data().fighter);
    assert_eq!(f.lucky_floor, Some(pillars));
    assert!(hp_against(&f, &opponent, pillars) > hp_against(&f, &opponent, sand));
    let data = data();
    let changed = |traits: &[Trait]| {
        let mut f = with_traits(traits);
        f.loadout = 1;
        f.begin_melee_week(plan(Activity::Rest), StaffEffects::default(), &data);
        f.morale.value()
    };
    let lost = data.fighter.traits.superstitious.loadout_morale;
    assert_eq!(changed(&[Trait::Superstitious]), Morale::NEUTRAL - lost);
    assert_eq!(changed(&[]), Morale::NEUTRAL);
}

#[test]
fn a_career_earns_traits() {
    let rules = &data().fighter;
    let traits = &rules.traits;
    let (sand, pillars) = (ArenaKind::Sand, ArenaKind::Pillars);
    let (winner, other) = (named(&[], 2, "Spiculus"), named(&[], 3, "Crixus"));
    let mut f = named(&[], 1, "Flamma");
    for _ in 1..traits.spiteful.earned_defeats {
        f.remember(&winner, sand, FightResult::Lost, rules);
        f.remember(&other, sand, FightResult::Lost, rules);
    }
    assert_eq!(f.traits, []);
    f.remember(&winner, sand, FightResult::GaveUp, rules);
    assert_eq!(f.traits, [Trait::Spiteful]);
    assert_eq!(f.grudges, [(winner.id, winner.name.clone())]);
    let mut f = named(&[], 1, "Flamma");
    let wins = traits.superstitious.earned_wins;
    for _ in 1..wins {
        f.remember(&other, sand, FightResult::Won, rules);
    }
    f.remember(&other, pillars, FightResult::Won, rules);
    for _ in 1..wins {
        f.remember(&other, sand, FightResult::Won, rules);
    }
    assert_eq!(f.traits, []);
    f.remember(&other, sand, FightResult::Won, rules);
    assert_eq!(f.traits, [Trait::Superstitious]);
    assert_eq!(f.lucky_floor, Some(sand));
    let mut f = named(&[], 1, "Flamma");
    f.record.wins = traits.pack_leader.earned_wins;
    f.remember(&other, sand, FightResult::Lost, rules);
    assert_eq!(f.traits, []);
    f.remember(&other, sand, FightResult::Won, rules);
    assert_eq!(f.traits, [Trait::PackLeader]);
    let mut f = named(&[], 1, "Flamma");
    for _ in 1..traits.vain.earned_stages {
        f.on_stage(traits.vain.great_prestige, false, rules);
        f.on_stage(traits.vain.small_prestige, false, rules);
    }
    assert_eq!(f.traits, []);
    f.on_stage(traits.vain.small_prestige, true, rules);
    assert_eq!(f.traits, [Trait::Vain]);
}

#[test]
fn weeks_in_a_row_of_training_or_rest_earn_a_trait() {
    let data = data();
    let traits = &data.fighter.traits;
    let routine = |f: &mut CareerFighter, activity, weeks| {
        for _ in 0..weeks {
            f.begin_melee_week(plan(activity), StaffEffects::default(), &data);
        }
    };
    let mut f = with_traits(&[]);
    routine(
        &mut f,
        Activity::Train,
        traits.workaholic.earned_trainings - 1,
    );
    routine(&mut f, Activity::Melee(ColosseumId(0)), 1);
    routine(
        &mut f,
        Activity::Train,
        traits.workaholic.earned_trainings - 1,
    );
    assert_eq!(f.traits, []);
    routine(&mut f, Activity::Train, 1);
    assert_eq!(f.traits, [Trait::Workaholic]);
    f.form = Form::full();
    routine(&mut f, Activity::Rest, traits.nonchalant.earned_rests);
    assert_eq!(f.traits, [Trait::Workaholic]);
    // Rest it needed does not count.
    let mut f = with_traits(&[]);
    routine(&mut f, Activity::Rest, traits.nonchalant.earned_rests);
    assert_eq!(f.traits, []);
    f.form = Form::full();
    routine(&mut f, Activity::Rest, traits.nonchalant.earned_rests);
    assert_eq!(f.traits, [Trait::Nonchalant]);
}

#[test]
fn a_melee_is_remembered_as_its_winner_beating_all_the_others() {
    let rules = &data().fighter;
    let sand = ArenaKind::Sand;
    let (lost, won) = (FightResult::Lost, FightResult::Won);
    let mut melee = vec![
        named(&[Trait::Spiteful], 1, "Flamma"),
        named(&[Trait::Spiteful, Trait::Superstitious], 2, "Spiculus"),
        named(&[], 3, "Crixus"),
    ];
    CareerFighter::remember_melee(&mut melee, &[lost, won, lost], sand, rules);
    // Lost to the winner, not to the other loser.
    assert_eq!(melee[0].grudges, [(2, melee[1].name.clone())]);
    assert_eq!(melee[1].lucky_floor, Some(sand));
    melee[1].grudges = vec![(1, melee[0].name.clone()), (3, melee[2].name.clone())];
    CareerFighter::remember_melee(&mut melee, &[lost, won, FightResult::GaveUp], sand, rules);
    assert_eq!(melee[1].grudges, []);
    assert_eq!(melee[1].win_streak, Some((sand, 2)));
    assert_eq!(melee[0].win_streak, None);
    // A spiteful one goes for its grudges first, stronger with one there.
    let floor = Floor::new(sand, Element::Sand);
    let start = melee_start(&melee, &[], floor, 0, &data());
    assert_eq!(start.hunts, [(FighterId(0), FighterId(1))]);
    let without = [melee[0].clone(), melee[2].clone()];
    let without = melee_start(&without, &[], floor, 0, &data());
    assert!(start.fighters[0].stats.hp > without.fighters[0].stats.hp);
}

#[test]
fn a_pack_leader_lifts_the_others_of_its_club() {
    let rules = &data().fighter;
    let lift = rules.traits.pack_leader.weekly_morale;
    let neutral = Morale::NEUTRAL;
    let mut gone = with_traits(&[Trait::PackLeader]);
    gone.status = Status::Dead;
    let mut club = vec![with_traits(&[Trait::PackLeader]), with_traits(&[])];
    CareerFighter::follow_pack_leaders(&mut club, rules);
    let morale: Vec<u32> = club.iter().map(|f| f.morale.value()).collect();
    assert_eq!(morale, [neutral, neutral + lift]);
    let mut leaderless = vec![gone, with_traits(&[])];
    CareerFighter::follow_pack_leaders(&mut leaderless, rules);
    assert_eq!(leaderless[1].morale.value(), neutral);
}

#[test]
fn orders_set_the_surrender_threshold_even_for_a_proud_fighter() {
    let data = data();
    let mut proud = fighter(1);
    proud.personality.temperament = Temperament::Proud;
    let mut weak = fighter(2);
    weak.stats = Stats::from_array(weak.stats.to_array().map(|v| v / 2));
    assert!(proud.stronger_than(&weak, &data.fighter));
    let floor = Floor::new(ArenaKind::Sand, Element::Sand);
    let threshold = |f: &CareerFighter| {
        let arena = f.duel_arena(&weak, (floor, Refused::NONE), 0, &data);
        (arena.fighters[0].surrender_hp, arena.fighters[0].stats.hp)
    };
    // Its own threshold, lowered by pride against a weaker opponent.
    let (own, hp) = threshold(&proud);
    let personality = &data.fighter.personality;
    let pride = personality.proud_surrender_percent;
    assert_eq!(
        own,
        percent_of(proud.personality.surrender_hp(hp, personality), pride)
    );
    // Ordered: the threshold the player chose, pride or not.
    for percent in [30, 0] {
        proud.orders.surrender = Some(percent);
        assert_eq!(threshold(&proud), (percent_of(hp, percent), hp));
    }
}

#[test]
fn a_trainer_spares_form() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(0);
    let mut f = fighter(7);
    f.form = Form::new(50);
    let coaching = Coaching {
        progress_percent: 50,
        form_spared: 3,
    };
    let staff = StaffEffects {
        coaching,
        ..StaffEffects::default()
    };
    f.play_week(plan(Activity::Train), None, staff, &mut rng, &data)
        .unwrap();
    assert_eq!(f.form.value(), 48);
    let spared_all = StaffEffects {
        coaching: Coaching {
            form_spared: 99,
            ..coaching
        },
        ..staff
    };
    f.play_week(plan(Activity::Train), None, spared_all, &mut rng, &data)
        .unwrap();
    assert_eq!(f.form.value(), 48);
}

#[test]
fn the_form_foretold_is_the_form_the_week_leaves() {
    let data = data();
    let staff = StaffEffects {
        coaching: Coaching {
            progress_percent: 0,
            form_spared: 2,
        },
        ..StaffEffects::default()
    };
    for activity in [
        Activity::Rest,
        Activity::Train,
        Activity::Fight(ColosseumId(0)),
    ] {
        let mut f = fighter(7);
        f.form = Form::new(50);
        let foretold = f.form_after_week(activity, staff.coaching, &data.fighter);
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        f.play_week(plan(activity), None, staff, &mut rng, &data)
            .unwrap();
        assert_eq!(f.form, foretold, "{activity:?}");
    }
}

#[test]
fn a_doctor_s_care_shortens_recovery_more_at_its_price() {
    let data = data();
    let injury = Injury {
        location: Location::Body,
        severity: Severity::Severe,
        weeks_left: 8,
    };
    let medicine = Medicine {
        care_weeks_off_percent: 25,
        care_cost_percent: 150,
        after_effect_spared_percent: 0,
    };
    let staff = StaffEffects {
        medicine,
        ..StaffEffects::default()
    };
    let cared = |staff: StaffEffects| {
        let mut f = fighter(7);
        f.injuries = vec![injury];
        let mut rng = ChaCha8Rng::seed_from_u64(0);
        let rest = WeekPlan {
            activity: Activity::Rest,
            care: true,
            refused: Refused::NONE,
            loadout: 0,
            focus: None,
        };
        let report = f.play_week(rest, None, staff, &mut rng, &data).unwrap();
        (report.care_cost, f.injuries[0].weeks_left)
    };
    let severe = data.fighter.care.injury_cost.severe;
    // Half the 8 weeks kept without a doctor, a quarter with it, then a week heals.
    assert_eq!(cared(StaffEffects::default()), (severe, 3));
    assert_eq!(cared(staff), (severe * 3 / 2, 1));
}

#[test]
fn a_fight_costs_form_and_moves_fame() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let mut f = fighter(7);
    let report = f
        .play_week(
            plan(Activity::Fight(ColosseumId(0))),
            None,
            StaffEffects::default(),
            &mut rng,
            &data,
        )
        .unwrap();
    let fight = report.fight.unwrap();
    if f.status == Status::Active {
        assert_eq!(f.form.value(), 80);
    }
    assert_eq!(f.fame, Fame::default().changed_by(fight.fame_change));
}

#[test]
fn injuries_heal_and_are_reported() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(2);
    let mut f = fighter(7);
    let injury = Injury {
        location: crate::fighter::injury::Location::Head,
        severity: crate::fighter::injury::Severity::Light,
        weeks_left: 1,
    };
    f.injuries.push(injury);
    let report = f
        .play_week(
            plan(Activity::Rest),
            None,
            StaffEffects::default(),
            &mut rng,
            &data,
        )
        .unwrap();
    assert_eq!(report.healed_injuries, vec![injury]);
    assert_eq!(f.injuries, []);
}

#[test]
fn a_fighter_keeps_the_loadout_its_plan_chose_and_fights_in_it() {
    let data = data();
    let mut f = fighter(7);
    f.class = ClassId(0);
    f.ease = vec![40, 90];
    assert_eq!(f.preferred_loadout(), 1);
    f.ease = vec![70, 70];
    assert_eq!(f.preferred_loadout(), 0);
    let rest = WeekPlan {
        loadout: 1,
        ..plan(Activity::Rest)
    };
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    f.play_week(rest, None, StaffEffects::default(), &mut rng, &data);
    assert_eq!(f.loadout, 1);
    assert_eq!(suggested_plan(&f, 2).loadout, 1);
    let at = Vec2::new(0.0, 0.0);
    let fighter = f.combat_fighter(FighterId(0), Refused::NONE, &data, at);
    assert_eq!(
        Some(&fighter.spells[1]),
        data.classes[0].loadouts[1].spell.as_ref()
    );
}

#[test]
fn a_loadout_one_is_not_at_ease_with_weakens_and_fighting_in_it_helps() {
    let data = data();
    let rules = &data.fighter;
    let mut f = fighter(7);
    f.class = ClassId(0);
    f.ease = vec![100, 0];
    f.loadout = 1;
    let at = Vec2::new(0.0, 0.0);
    let awkward = f.combat_fighter(FighterId(0), Refused::NONE, &data, at);
    f.ease = vec![100, 100];
    let easy = f.combat_fighter(FighterId(0), Refused::NONE, &data, at);
    assert!(awkward.stats.melee_defense < easy.stats.melee_defense);
    assert_eq!(awkward.stats.hp, easy.stats.hp);
    assert_eq!((awkward.ease, easy.ease), (0, 100), "its AI sees its ease");
    f.ease = vec![100, 0];
    // Timid, so that it gives up early and lives to learn from the fight.
    f.personality.boldness = crate::fighter::personality::TraitValue::new(0);
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let fight = plan(Activity::Fight(ColosseumId(0)));
    let fight = WeekPlan {
        loadout: 1,
        ..fight
    };
    f.play_week(fight, None, StaffEffects::default(), &mut rng, &data);
    assert_eq!(f.ease, [100, rules.ease.per_fight]);
}

#[test]
fn injuries_illness_and_morale_shape_the_fighting_stats() {
    let rules = data().fighter;
    let mut f = fighter(7);
    let healthy = f.fighting_stats(&rules);
    assert_eq!(healthy, f.stats);
    f.injuries.push(Injury {
        location: crate::fighter::injury::Location::Leg(Side::Left),
        severity: crate::fighter::injury::Severity::Medium,
        weeks_left: 3,
    });
    assert!(f.fighting_stats(&rules).speed < healthy.speed);
    let data = data();
    let fighter = f.combat_fighter(FighterId(0), Refused::NONE, &data, Vec2::new(3.0, 10.0));
    let loadout = data.class(f.class).unwrap().loadout(f.loadout).unwrap();
    let equipped = loadout.stats(f.fighting_stats(&rules), f.ambidextrous, &rules.equipment);
    let equipped = rules.ease.stats(equipped, f.ease_with(f.loadout));
    assert_eq!(fighter.stats, equipped);
    assert_eq!(fighter.condition.injuries, f.injuries);
}

#[test]
fn a_head_wound_lowers_accuracy_not_attacks() {
    let rules = data().fighter;
    for severity in [
        crate::fighter::injury::Severity::Medium,
        crate::fighter::injury::Severity::Permanent,
    ] {
        let mut f = fighter(7);
        let healthy = f.fighting_stats(&rules);
        f.injuries.push(Injury {
            location: crate::fighter::injury::Location::Head,
            severity,
            weeks_left: 3,
        });
        let hurt = f.fighting_stats(&rules);
        assert!(hurt.accuracy < healthy.accuracy, "{severity:?}");
        assert_eq!(
            (hurt.melee_attack, hurt.ranged_attack),
            (healthy.melee_attack, healthy.ranged_attack)
        );
    }
}

#[test]
fn a_good_season_brings_stats_at_the_birthday() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let mut f = fighter(7);
    f.age = 25;
    f.potential = f.stats.map(|v| v * 2);
    let age = f.age;
    f.season_record = Record {
        wins: 8,
        losses: 2,
        draws: 0,
    };
    let before = f.stats;
    let gains = f.birthday(&mut rng, &data);
    assert_eq!(f.age, age + 1);
    assert!(gains > 0);
    let total = |s: Stats| s.to_array().iter().sum::<u32>();
    assert!(total(f.stats) >= total(before) + gains);
    assert_eq!(f.season_record, Record::default());
}

#[test]
fn retired_and_dead_fighters_play_no_more_weeks() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(4);
    for status in [Status::Retired, Status::Dead] {
        let mut f = fighter(7);
        f.status = status;
        let before = f.clone();
        assert_eq!(
            f.play_week(
                plan(Activity::Fight(ColosseumId(0))),
                None,
                StaffEffects::default(),
                &mut rng,
                &data
            ),
            None
        );
        assert_eq!(f, before);
    }
}

#[test]
fn a_fatal_blow_kills_or_leaves_a_severe_wound() {
    let mut data = data();
    let fallen = Ending {
        result: FightResult::Lost,
        died: true,
        stunned: false,
        knocked_out: false,
        severed: None,
        bled: None,
        spectacular_hits: 0,
    };
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let rules = &mut data.fighter;
    rules.injury.fatal_blow_survival = 0.0;
    let mut dead = fighter(1);
    dead.take_side(fallen, false, 0, &mut rng, rules);
    assert_eq!(dead.status, Status::Dead);
    rules.injury.fatal_blow_survival = 1.0;
    let mut survivor = fighter(1);
    let taken = survivor.take_side(fallen, false, 0, &mut rng, rules);
    assert_eq!(survivor.status, Status::Active);
    let wound = taken.wound.unwrap();
    assert_eq!(wound.severity, Severity::Severe);
    // The wound replaces the usual injury draw, and is the one reported.
    let (injury, _) = survivor.after_fight(
        taken,
        FormEvent::Fight,
        Medicine::default(),
        &mut rng,
        rules,
    );
    assert_eq!(injury, Some(wound));
    assert_eq!(survivor.injuries, [wound]);
    assert_eq!(survivor.record.losses, 1);
}

#[test]
fn a_fighter_without_its_armour_defends_weaker() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(4);
    let f = CareerFighter::random(&mut rng, &data);
    let at = Vec2::new(3.0, 10.0);
    let equipped = f.combat_fighter(FighterId(0), Refused::NONE, &data, at);
    let naked = Refused { armour: true };
    let bare = f.combat_fighter(FighterId(0), naked, &data, at);
    assert_eq!(
        bare.stats,
        naked.stats(equipped.stats, &data.fighter.equipment)
    );
    assert!(bare.stats.melee_defense < equipped.stats.melee_defense);
    assert_eq!(bare.stats.melee_attack, equipped.stats.melee_attack);
}

#[test]
fn refused_equipment_brings_fame_whatever_the_result() {
    let data = data();
    let rules = &data.fighter;
    let lost = Ending {
        result: FightResult::GaveUp,
        died: false,
        stunned: false,
        knocked_out: false,
        severed: None,
        bled: None,
        spectacular_hits: 0,
    };
    let armour = Refused { armour: true };
    let mut rng = ChaCha8Rng::seed_from_u64(5);
    let mut f = CareerFighter::random(&mut rng, &data);
    let equipped = f.clone().take_side(lost, false, 0, &mut rng, rules);
    let bare = f.take_side(lost, false, armour.fame_bonus(&rules.fame), &mut rng, rules);
    let bonus = i32::try_from(rules.fame.refused_armour).unwrap();
    assert_eq!(bare.fame_change, equipped.fame_change + bonus);
}

#[test]
fn a_week_s_fight_is_fought_without_what_the_plan_refuses() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(6);
    let mut f = CareerFighter::random(&mut rng, &data);
    let armour = Refused { armour: true };
    let week = WeekPlan {
        refused: armour,
        loadout: f.loadout,
        ..plan(Activity::Fight(ColosseumId(0)))
    };
    let expected = f.combat_fighter(FighterId(0), armour, &data, Vec2::new(0.0, 0.0));
    let report = f
        .play_week(week, None, StaffEffects::default(), &mut rng, &data)
        .unwrap();
    let fight = report.fight.unwrap();
    assert_eq!(fight.refused, armour);
    assert_eq!(fight.start(&data).fighters[0].stats, expected.stats);
}

#[test]
fn a_duel_is_fought_on_the_floor_of_its_arena() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let (a, b) = (
        CareerFighter::random(&mut rng, &data),
        CareerFighter::random(&mut rng, &data),
    );
    for (kind, element) in ArenaKind::ALL.into_iter().zip(Element::ALL) {
        let layout = data.combat.arenas.get(kind);
        let floor = Floor::new(kind, element);
        let (_, start, end) = a.duel(&b, (floor, Refused::NONE), &mut rng, &data);
        assert_eq!(start.element, Some(element));
        assert_eq!((start.width, start.height), (layout.width, layout.height));
        assert_eq!(start.speed_percent, layout.speed_percent);
        assert_eq!(start.pillars, layout.pillars);
        assert!(start.fighters[0].position.x < start.fighters[1].position.x);
        assert!(end.fighters.iter().all(|f| f.position.x <= layout.width));
    }
}

#[test]
fn a_fight_takes_the_arena_of_its_colosseum() {
    let data = data();
    let rome = data
        .world
        .colosseums
        .iter()
        .position(|c| c.arena == ArenaKind::Pillars)
        .expect("a colosseum with pillars");
    let rome = ColosseumId(u32::try_from(rome).unwrap());
    let mut rng = ChaCha8Rng::seed_from_u64(2);
    let mut f = CareerFighter::random(&mut rng, &data);
    let report = f
        .play_week(
            plan(Activity::Fight(rome)),
            None,
            StaffEffects::default(),
            &mut rng,
            &data,
        )
        .unwrap();
    let fight = report.fight.unwrap();
    assert_eq!(
        fight.start(&data).pillars,
        data.combat.arenas.pillars.pillars
    );
}

#[test]
fn a_fight_tells_who_survived_a_fatal_blow() {
    let mut data = data();
    for survival in [0.0, 1.0] {
        data.fighter.injury.fatal_blow_survival = survival;
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let fallen = (0..500).find_map(|_| {
            let mut mine = CareerFighter::random(&mut rng, &data);
            let mut theirs = CareerFighter::random(&mut rng, &data);
            let alone = [Medicine::default(); 2];
            let sand = Floor::new(ArenaKind::Sand, Element::Sand);
            let (summary, ..) = mine.fight(
                &mut theirs,
                (sand, Refused::NONE),
                FormEvent::Fight,
                alone,
                &mut rng,
                &data,
            );
            let mut arena = summary.start(&data);
            crate::duel::play(&mut arena);
            let i = arena.fighters.iter().position(|f| !f.is_alive())?;
            let beheaded = arena.fighters[i].severed == Some(Location::Head);
            (!beheaded).then_some((summary, i, [mine, theirs]))
        });
        let (summary, i, fighters) = fallen.expect("a fighter falls at 0 HP in 500 fights");
        let survived = survival > 0.5;
        assert_eq!(summary.survived_fatal_blow[i], survived);
        assert!(!summary.survived_fatal_blow[1 - i]);
        assert_eq!(fighters[i].status == Status::Dead, !survived);
    }
}

#[test]
fn a_beheaded_fighter_dies_and_a_severed_limb_stays_lost() {
    let mut data = data();
    let cut = |severed| Ending {
        result: FightResult::Lost,
        died: severed == Location::Head,
        stunned: true,
        knocked_out: false,
        severed: Some(severed),
        bled: None,
        spectacular_hits: 0,
    };
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let rules = &mut data.fighter;
    // Even a fighter sure to survive a fatal blow, or keep a stun's wound.
    rules.injury.fatal_blow_survival = 1.0;
    rules.injury.stun_wound_chance = 1.0;
    let mut beheaded = fighter(1);
    let taken = beheaded.take_side(cut(Location::Head), false, 0, &mut rng, rules);
    assert_eq!((beheaded.status, taken.wound), (Status::Dead, None));
    let arm = Location::Arm(Side::Left);
    let mut maimed = fighter(1);
    let taken = maimed.take_side(cut(arm), false, 0, &mut rng, rules);
    assert_eq!(maimed.status, Status::Active);
    assert_eq!(taken.wound, Some(severed_limb_wound(arm)));
    // A lost limb is a defeat, not a surrender: no fame lost.
    assert_eq!(taken.fame_change, 0);
    // No doctor gives a limb back.
    let medicine = Medicine {
        after_effect_spared_percent: 100,
        ..Medicine::default()
    };
    let (injury, spared) = maimed.after_fight(taken, FormEvent::Fight, medicine, &mut rng, rules);
    assert_eq!((injury, spared), (Some(severed_limb_wound(arm)), false));
    assert!(maimed.injuries[0].is_lost());
    assert_eq!(maimed.status, Status::Active);
    // The model may cut the same arm again: a stump, no second lost arm.
    let taken = maimed.take_side(cut(arm), false, 0, &mut rng, rules);
    assert_eq!(taken.wound, None);
    // A leg too: it fights on. The other arm: it retires at once.
    for (limb, status) in [
        (Location::Leg(Side::Left), Status::Active),
        (Location::Arm(Side::Right), Status::Retired),
    ] {
        let taken = maimed.take_side(cut(limb), false, 0, &mut rng, rules);
        maimed.after_fight(taken, FormEvent::Fight, medicine, &mut rng, rules);
        assert_eq!(maimed.status, status);
    }
}

#[test]
fn a_stun_may_leave_a_severe_head_wound() {
    let mut data = data();
    let knocked_out = Ending {
        result: FightResult::Lost,
        died: false,
        stunned: true,
        knocked_out: true,
        severed: None,
        bled: None,
        spectacular_hits: 0,
    };
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let rules = &mut data.fighter;
    rules.injury.stun_wound_chance = 1.0;
    let mut f = fighter(1);
    let taken = f.take_side(knocked_out, false, 0, &mut rng, rules);
    assert_eq!(f.status, Status::Active);
    let wound = taken.wound.unwrap();
    assert_eq!(
        (wound.location, wound.severity),
        (Location::Head, Severity::Severe)
    );
    // A knock-out is a defeat, not a surrender: no fame lost.
    assert_eq!(taken.fame_change, 0);
    rules.injury.stun_wound_chance = 0.0;
    let taken = fighter(1).take_side(knocked_out, false, 0, &mut rng, rules);
    assert_eq!(taken.wound, None);
}

#[test]
fn a_bleeding_leaves_at_most_a_medium_wound_where_it_bled() {
    let data = data();
    let arm = Location::Arm(Side::Left);
    let bled = Ending {
        result: FightResult::GaveUp,
        died: false,
        stunned: false,
        knocked_out: false,
        severed: None,
        bled: Some(arm),
        spectacular_hits: 0,
    };
    let mut rng = ChaCha8Rng::seed_from_u64(2);
    for _ in 0..50 {
        let taken = fighter(1).take_side(bled, false, 0, &mut rng, &data.fighter);
        let wound = taken.wound.unwrap();
        assert_eq!(wound.location, arm);
        assert!(matches!(wound.severity, Severity::Light | Severity::Medium));
    }
}

#[test]
fn the_start_of_a_fight_replays_it() {
    let data = data();
    let mut rng = ChaCha8Rng::seed_from_u64(5);
    let mut f = fighter(7);
    let report = f
        .play_week(
            plan(Activity::Fight(ColosseumId(0))),
            None,
            StaffEffects::default(),
            &mut rng,
            &data,
        )
        .unwrap();
    let fight = report.fight.unwrap();
    let mut replay = fight.start(&data);
    assert_eq!(replay.tick, 0);
    play(&mut replay);
    assert_eq!(replay.tick, fight.ticks);
    assert_eq!(Report::new(&replay), fight.report);
    assert_eq!(!replay.fighters[0].is_alive(), fight.died);
}

#[test]
fn the_opponent_given_is_the_one_met_and_can_die() {
    let data = data();
    let fight = Activity::Fight(ColosseumId(0));
    for seed in 0..20 {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut f = fighter(7);
        let mut opponent = fighter(seed + 100);
        let report = f
            .play_week(
                plan(fight),
                Some((&mut opponent, Medicine::default())),
                StaffEffects::default(),
                &mut rng,
                &data,
            )
            .unwrap();
        let summary = report.fight.unwrap();
        assert_eq!(summary.opponent(), Some(&fighter(seed + 100)));
        let mut replay = summary.start(&data);
        play(&mut replay);
        // Fallen at 0 HP, it may survive the fatal blow.
        let died = !replay.fighters[1].is_alive() && !summary.survived_fatal_blow[1];
        assert_eq!(opponent.status == Status::Dead, died, "seed {seed}");
    }
}

#[test]
fn the_suggested_plan_rests_the_tired_and_the_hurt() {
    let mut f = fighter(7);
    assert_eq!(
        suggested_plan(&f, 1).activity,
        Activity::Fight(ColosseumId(0))
    );
    assert_eq!(suggested_plan(&f, 2).activity, Activity::Train);
    f.form = Form::new(REST_BELOW_FORM - 1);
    assert_eq!(suggested_plan(&f, 1).activity, Activity::Rest);
    f.form = Form::full();
    f.injuries.push(Injury {
        location: crate::fighter::injury::Location::Body,
        severity: Severity::Medium,
        weeks_left: 3,
    });
    assert_eq!(
        suggested_plan(&f, 1),
        WeekPlan {
            activity: Activity::Rest,
            care: true,
            refused: Refused::NONE,
            loadout: f.loadout,
            focus: None,
        }
    );
}

#[test]
fn the_suggested_plan_follows_the_orders_but_rests_the_tired() {
    let mut f = fighter(7);
    let rome = ColosseumId(1);
    let armour = Refused { armour: true };
    let week = |f: &CareerFighter, w| suggested_plan(f, w).activity;
    f.orders = Orders {
        activity: Duty::Fight(rome),
        refused: armour,
        ..Orders::default()
    };
    assert_eq!(
        (week(&f, 1), week(&f, 2)),
        (Activity::Fight(rome), Activity::Fight(rome))
    );
    assert_eq!(suggested_plan(&f, 2).refused, armour);
    f.orders.activity = Duty::Alternate(rome);
    assert_eq!(
        (week(&f, 1), week(&f, 2)),
        (Activity::Fight(rome), Activity::Train)
    );
    f.orders.activity = Duty::Train;
    assert_eq!(week(&f, 1), Activity::Train);
    f.orders.activity = Duty::Rest;
    assert_eq!(week(&f, 1), Activity::Rest);
    f.orders.activity = Duty::Fight(rome);
    f.form = Form::new(REST_BELOW_FORM - 1);
    assert_eq!(week(&f, 2), Activity::Rest);
}

#[test]
fn same_seed_same_career() {
    let career = || {
        let data = data();
        let mut rng = ChaCha8Rng::seed_from_u64(9);
        let mut f = CareerFighter::random(&mut rng, &data);
        let reports: Vec<_> = (0..10)
            .filter_map(|_| {
                f.play_week(
                    plan(Activity::Fight(ColosseumId(0))),
                    None,
                    StaffEffects::default(),
                    &mut rng,
                    &data,
                )
            })
            .collect();
        (f, reports)
    };
    assert_eq!(career(), career());
}

#[test]
fn a_tie_grows_in_its_club_and_fades_elsewhere() {
    let data = data();
    let rules = &data.world.ties;
    let mut fighter = CareerFighter::random(&mut ChaCha8Rng::seed_from_u64(1), &data);
    fighter.change_tie(Club::Rival(0), rules.released);
    fighter.tie_week(Some(Club::Player), rules);
    assert_eq!(
        fighter.tie(Club::Player),
        i32::try_from(rules.weekly).unwrap()
    );
    let faded = rules.released + i32::try_from(rules.decay).unwrap();
    assert_eq!(fighter.tie(Club::Rival(0)), faded);
    fighter.change_tie(Club::Player, 1000);
    assert_eq!(fighter.tie(Club::Player), MAX_SCORE);
    for _ in 0..200 {
        fighter.tie_week(None, rules);
    }
    assert_eq!(fighter.ties, []);
}
