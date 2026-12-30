use rand_chacha::rand_core::Rng;

use super::formulas::segment_distance;
use super::*;
use crate::ai::UtilityAi;
use crate::design_data::{AccuracyDrop, PoisonData};
use crate::fighter::injury::{Side, roll_location};
use crate::fighter::{FighterId, Gauge, Lasting, Stats, test_fighter as fighter, test_thrower};

struct Fixed(Action);

impl CombatAi for Fixed {
    fn decide(&mut self, _: &Arena, _: FighterId) -> Action {
        self.0
    }
}

const HIT: Action = Action::Cast {
    spell: 0,
    target: FighterId(1),
};
/// Damage of the test spell between two test fighters: 10 × 100 / 110, rounded up.
const HIT_DAMAGE: u32 = 10;

/// Fighter 0 hits fighter 1, `gap` meters between their edges.
fn duel(gap: f64) -> Arena {
    let fighters = vec![fighter(0, 5.0, 5.0), fighter(1, 6.0 + gap, 5.0)];
    Arena::new(20.0, 20.0, fighters, 0)
}

#[test]
fn the_arena_keeps_the_tick_of_the_last_blow_taking_hp() {
    let mut arena = duel(0.5);
    play(
        &mut arena,
        &[Action::Wait, Action::Wait],
        TICKS_PER_DECISION,
    );
    assert_eq!(arena.last_blow, 0);
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.last_blow, TICKS_PER_DECISION);
}

#[test]
fn casts_on_a_target_in_reach() {
    let mut arena = duel(0.5);
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100 - HIT_DAMAGE);
    assert_eq!(arena.fighters[0].endurance.current, 40);
    assert_eq!(arena.fighters[0].cooldowns[0], 30);
    assert_eq!(arena.fighters[0].action, Action::Wait);
}

#[test]
fn mana_and_endurance_come_back_each_second_up_to_the_max() {
    let mut arena = duel(2.0);
    for f in &mut arena.fighters {
        f.mana = Gauge::full(50, 4);
        f.endurance = Gauge::full(50, 3);
        f.mana.current = 0;
        f.endurance.current = 48;
    }
    arena.fighters[1].surrendered = true;
    play(&mut arena, &[Action::Wait, Action::Wait], TICKS_PER_SECOND);
    assert_eq!(arena.fighters[0].mana.current, 0, "not a whole second yet");
    play(&mut arena, &[Action::Wait, Action::Wait], 1);
    assert_eq!(arena.fighters[0].mana.current, 4);
    assert_eq!(arena.fighters[0].endurance.current, 50);
    // Out of the fight, it recovers nothing.
    assert_eq!(arena.fighters[1].mana.current, 0);
}

#[test]
fn does_not_cast_out_of_reach() {
    let mut arena = duel(2.0);
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100);
    assert_eq!(arena.fighters[0].endurance.current, 50);
}

#[test]
fn waits_for_the_cooldown() {
    let mut arena = duel(0.5);
    play(&mut arena, &[HIT, Action::Wait], 30);
    assert_eq!(arena.fighters[1].hp, 100 - HIT_DAMAGE);
    // Tick 30: cooldown over and a new decision.
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100 - 2 * HIT_DAMAGE);
}

#[test]
fn stops_casting_without_resource() {
    let mut arena = duel(0.5);
    play(&mut arena, &[HIT, Action::Wait], 600);
    // 50 endurance, 10 per cast: 5 casts.
    assert_eq!(arena.fighters[1].hp, 100 - 5 * HIT_DAMAGE);
    assert_eq!(arena.fighters[0].endurance.current, 0);
}

fn play(arena: &mut Arena, actions: &[Action], ticks: u32) {
    let mut ais: Vec<Box<dyn CombatAi>> = actions
        .iter()
        .map(|&a| Box::new(Fixed(a)) as Box<dyn CombatAi>)
        .collect();
    for _ in 0..ticks {
        tick(arena, &mut ais);
    }
}

#[test]
fn moves_at_its_speed() {
    let mut arena = Arena::new(20.0, 20.0, vec![fighter(0, 5.0, 5.0)], 0);
    // The direction's length must not change the speed.
    play(&mut arena, &[Action::Move(Vec2::new(10.0, 0.0))], 30);
    // Speed 30 → 3 m/s, for one second.
    let position = arena.fighters[0].position;
    assert!((position.x - 8.0).abs() < 1e-9, "{position:?}");
    assert!((position.y - 5.0).abs() < 1e-9, "{position:?}");
}

#[test]
fn two_fighters_do_not_overlap() {
    let mut arena = Arena::new(
        20.0,
        20.0,
        vec![fighter(0, 5.0, 5.0), fighter(1, 8.0, 5.0)],
        0,
    );
    let actions = [
        Action::Move(Vec2::new(1.0, 0.0)),
        Action::Move(Vec2::new(-1.0, 0.0)),
    ];
    play(&mut arena, &actions, 60);
    let (a, b) = (arena.fighters[0].position, arena.fighters[1].position);
    let distance = Vec2::new(b.x - a.x, b.y - a.y).length();
    assert!(distance >= 2.0 * RADIUS - 1e-9, "{distance}");
}

#[test]
fn a_fighter_walking_into_one_down_is_pushed_back_alone() {
    let mut arena = Arena::new(
        20.0,
        20.0,
        vec![fighter(0, 5.0, 5.0), fighter(1, 6.5, 5.0)],
        0,
    );
    arena.fighters[1].stunned_ticks = 1_000;
    play(
        &mut arena,
        &[Action::Move(Vec2::new(1.0, 0.0)), Action::Wait],
        60,
    );
    let (a, b) = (arena.fighters[0].position, arena.fighters[1].position);
    assert_eq!(b, Vec2::new(6.5, 5.0));
    assert!(b.x - a.x >= 2.0 * RADIUS - 1e-9, "{}", b.x - a.x);
}

fn stats(melee_attack: u32, ranged_attack: u32, melee_defense: u32, ranged_defense: u32) -> Stats {
    Stats {
        hp: 100,
        melee_attack,
        ranged_attack,
        accuracy: 30,
        speed: 30,
        melee_defense,
        ranged_defense,
    }
}

#[test]
fn defense_reduces_damage() {
    let attacker = stats(100, 0, 0, 0);
    assert_eq!(damage(&attacker, &stats(0, 0, 0, 0), Range::Melee), 100);
    assert_eq!(damage(&attacker, &stats(0, 0, 100, 0), Range::Melee), 50);
    assert_eq!(damage(&attacker, &stats(0, 0, 300, 0), Range::Melee), 25);
}

#[test]
fn melee_and_ranged_use_their_own_stats() {
    let attacker = stats(100, 60, 0, 0);
    let defender = stats(0, 0, 100, 200);
    assert_eq!(damage(&attacker, &defender, Range::Melee), 50);
    assert_eq!(damage(&attacker, &defender, Range::Ranged), 20);
}

#[test]
fn defense_never_cancels_damage() {
    let attacker = stats(1, 0, 0, 0);
    let defender = stats(0, 0, u32::MAX, 0);
    assert_eq!(damage(&attacker, &defender, Range::Melee), 1);
    assert_eq!(damage(&attacker, &defender, Range::Ranged), 0);
}

#[test]
fn damage_does_not_overflow() {
    let attacker = stats(u32::MAX, 0, 0, 0);
    assert_eq!(
        damage(&attacker, &stats(0, 0, 0, 0), Range::Melee),
        u32::MAX
    );
}

const ACCURACY: AccuracyRules = AccuracyRules {
    even_percent: 80,
    min_percent: 25,
    max_percent: 95,
};

fn aim(accuracy: u32, speed: u32) -> u32 {
    let attacker = Stats {
        accuracy,
        ..stats(0, 0, 0, 0)
    };
    let defender = Stats {
        speed,
        ..stats(0, 0, 0, 0)
    };
    hit_percent(&attacker, &defender, &ACCURACY)
}

#[test]
fn accuracy_against_speed_sets_the_chance_to_hit() {
    assert_eq!(aim(30, 30), 80);
    // 80 × 2 × 40 / 70, rounded down.
    assert_eq!(aim(40, 30), 91);
    assert_eq!(aim(20, 30), 64);
    assert_eq!(aim(300, 30), 95);
    assert_eq!(aim(0, 30), 25);
    assert_eq!(aim(0, 0), 80);
    assert_eq!(aim(u32::MAX, u32::MAX), 80);
    assert_eq!(
        hit_percent(
            &stats(0, 0, 0, 0),
            &stats(0, 0, 0, 0),
            &AccuracyRules::ALWAYS
        ),
        100
    );
}

#[test]
fn a_miss_spends_the_spell_and_deals_nothing() {
    let mut arena = duel(0.5).with_accuracy(AccuracyRules {
        even_percent: 50,
        min_percent: 50,
        max_percent: 50,
    });
    // 5 casts, each one tick after the last cooldown.
    for _ in 0..5 {
        play(&mut arena, &[HIT, Action::Wait], 30);
    }
    let missed = arena
        .log
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Cast { missed: true, .. }))
        .count();
    assert_eq!(arena.log.len(), 5);
    assert!((1..5).contains(&missed), "{missed} missed");
    let hits = u32::try_from(5 - missed).unwrap();
    assert_eq!(arena.fighters[1].hp, 100 - hits * HIT_DAMAGE);
    assert_eq!(arena.fighters[0].endurance.current, 0);
    for event in &arena.log {
        if let EventKind::Cast {
            missed: true,
            damage,
            ..
        } = event.kind
        {
            assert_eq!(damage, 0);
        }
    }
}

#[test]
fn misses_follow_the_seed() {
    let rules = AccuracyRules {
        even_percent: 50,
        min_percent: 50,
        max_percent: 50,
    };
    let fight = |seed| {
        let fighters = vec![fighter(0, 5.0, 5.0), fighter(1, 6.5, 5.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, seed).with_accuracy(rules);
        play(&mut arena, &[HIT, Action::Wait], 150);
        arena.log
    };
    assert_eq!(fight(1), fight(1));
}

const HIT_BACK: Action = Action::Cast {
    spell: 0,
    target: FighterId(0),
};

/// Two fighters one hit from death strike each other on the first tick, fighter 1 at
/// `speed_1`: the winner's index.
fn trade(speed_1: u32, seed: u64) -> usize {
    let mut fighters = vec![fighter(0, 5.0, 5.0), fighter(1, 6.5, 5.0)];
    fighters[1].stats.speed = speed_1;
    for f in &mut fighters {
        f.hp = HIT_DAMAGE;
    }
    let mut arena = Arena::new(20.0, 20.0, fighters, seed);
    play(&mut arena, &[HIT, HIT_BACK], 1);
    let alive: Vec<usize> = (0..2).filter(|&i| arena.fighters[i].is_alive()).collect();
    assert_eq!(alive.len(), 1, "exactly one strikes first");
    alive[0]
}

#[test]
fn the_faster_strikes_first_on_the_same_tick() {
    assert_eq!(trade(31, 0), 1);
    assert_eq!(trade(29, 0), 0);
}

#[test]
fn a_draw_decides_between_equal_speeds() {
    let winners: Vec<usize> = (0..20).map(|seed| trade(30, seed)).collect();
    assert!(winners.contains(&0) && winners.contains(&1), "{winners:?}");
    assert_eq!(
        winners,
        (0..20).map(|seed| trade(30, seed)).collect::<Vec<_>>()
    );
}

const STUN: StunRules = StunRules {
    blunt_hundredths: 500,
    cutting_hundredths: 167,
    head_injury_percent: 50,
    ticks: 60,
    rise_percent_most_timid: 30,
    rise_percent_boldest: 90,
    rise_percent_lost_per_stun: 20,
};

#[test]
fn heavy_blunt_hits_stun_most_and_head_injuries_more_still() {
    use crate::fighter::injury::{Injury, Severity};

    // 100 HP: 10 damage is a tenth of them.
    let mut target = fighter(1, 0.0, 0.0);
    let chance = |damage, kind, target: &Fighter| stun_chance(damage, (kind, 100), target, &STUN);
    assert_eq!(chance(10, DamageKind::Blunt, &target), 500);
    assert_eq!(chance(20, DamageKind::Blunt, &target), 1000);
    // A third of the blunt chance.
    assert_eq!(chance(20, DamageKind::Cutting, &target), 334);
    assert_eq!(chance(20, DamageKind::Neutral, &target), 0);
    assert_eq!(chance(1000, DamageKind::Blunt, &target), 10_000);
    let head = Injury {
        location: Location::Head,
        severity: Severity::Permanent,
        weeks_left: 0,
    };
    target.condition.injuries = vec![head, head];
    assert_eq!(chance(20, DamageKind::Blunt, &target), 2000);
    target.stats.hp = 0;
    assert_eq!(chance(20, DamageKind::Blunt, &target), 0);
}

#[test]
fn a_spell_multiplies_the_chance_to_stun_of_its_damage_kind() {
    use crate::fighter::injury::{Injury, Severity};

    let mut target = fighter(1, 0.0, 0.0);
    let chance = |kind, percent, target: &Fighter| stun_chance(10, (kind, percent), target, &STUN);
    assert_eq!(chance(DamageKind::Blunt, 0, &target), 0);
    assert_eq!(chance(DamageKind::Blunt, 150, &target), 750);
    // Rounded down once, at the end: 167 × 1.5.
    assert_eq!(chance(DamageKind::Cutting, 150, &target), 250);
    for kind in [DamageKind::Piercing, DamageKind::Neutral] {
        assert_eq!(chance(kind, 300, &target), 0);
    }
    // At most sure.
    assert_eq!(chance(DamageKind::Blunt, 2_000, &target), 10_000);
    assert_eq!(chance(DamageKind::Blunt, u32::MAX, &target), 10_000);
    target.condition.injuries = vec![Injury {
        location: Location::Head,
        severity: Severity::Permanent,
        weeks_left: 0,
    }];
    assert_eq!(chance(DamageKind::Blunt, 300, &target), 2_250);
}

#[test]
fn the_bold_get_up_more_often_and_every_stun_makes_it_harder() {
    use crate::fighter::personality::TraitValue;

    let mut f = fighter(0, 0.0, 0.0);
    let rise = |f: &Fighter, boldness| {
        let mut f = f.clone();
        f.condition.personality.boldness = TraitValue::new(boldness);
        rise_percent(&f, &STUN)
    };
    f.stuns = 1;
    assert_eq!((rise(&f, 0), rise(&f, 50), rise(&f, 100)), (30, 60, 90));
    f.stuns = 3;
    assert_eq!((rise(&f, 0), rise(&f, 100)), (0, 50));
}

/// `duel(0.5)` where fighter 0's first hit surely stuns, and a fighter gets up with
/// `rise_percent`.
fn stunning_duel(rise_percent: u32) -> Arena {
    let mut arena = duel(0.5);
    arena.stun = StunRules {
        blunt_hundredths: 10_000,
        rise_percent_most_timid: rise_percent,
        rise_percent_boldest: rise_percent,
        ..STUN
    };
    arena
}

#[test]
fn a_stunned_fighter_stays_down_unhit_then_gets_up() {
    let mut arena = stunning_duel(100);
    play(&mut arena, &[HIT, Action::Wait], 1);
    let down = &arena.fighters[1];
    assert_eq!((down.hp, down.stuns, down.stunned_ticks), (90, 1, 60));
    assert!(down.is_fighting() && !down.is_standing());
    assert_eq!(
        arena.log.last().map(|e| e.kind),
        Some(EventKind::Stun {
            fighter: FighterId(1)
        })
    );
    // Fighter 0's cooldown ends at tick 30, but nobody hits a fighter down,
    // and the fighter down neither hits back nor moves.
    play(&mut arena, &[HIT, HIT_BACK], 59);
    assert_eq!(arena.fighters[1].hp, 90);
    assert_eq!(arena.fighters[0].hp, 100);
    assert!(!arena.is_over());
    // Tick 60: it gets up, and is hit again at once.
    play(&mut arena, &[HIT, Action::Wait], 1);
    let kinds: Vec<EventKind> = arena.log.iter().map(|e| e.kind).collect();
    assert!(kinds.contains(&EventKind::Rise {
        fighter: FighterId(1)
    }));
    assert_eq!(arena.fighters[1].hp, 80);
}

#[test]
fn a_fighter_who_does_not_get_up_is_knocked_out_alive() {
    let mut arena = stunning_duel(0);
    play(&mut arena, &[HIT, Action::Wait], 61);
    let out = &arena.fighters[1];
    assert!(out.knocked_out && out.is_alive() && !out.is_fighting());
    assert!(arena.is_over());
    assert_eq!(
        arena.log.last().map(|e| e.kind),
        Some(EventKind::KnockedOut {
            fighter: FighterId(1)
        })
    );
    let report = crate::log::Report::new(&arena);
    assert_eq!(report.winner, Some(FighterId(0)));
    assert!(report.fighters[1].knocked_out && report.fighters[1].stuns == 1);
}

const CUT: CutRules = CutRules {
    limb_hundredths: 20,
    head_hundredths: 5,
    fatal_head_percent: 30,
};

const SURE: CutRules = CutRules {
    limb_hundredths: 10_000,
    head_hundredths: 10_000,
    fatal_head_percent: 100,
};

/// Hits land only on `head`, `body`, `arm` or `leg`, by these weights.
const fn landing(head: u32, body: u32, arm: u32, leg: u32) -> LocationWeights {
    LocationWeights {
        head,
        body,
        arm,
        leg,
    }
}

/// `duel(0.5)` where fighter 0 strikes with a cutting weapon, landing by `hits` and
/// severing by `cut`.
fn cutting_duel(cut: CutRules, hits: LocationWeights) -> Arena {
    let mut arena = duel(0.5);
    arena.fighters[0].spells[0].damage_kind = DamageKind::Cutting;
    arena.cut = cut;
    arena.hits = Some(hits);
    arena
}

#[test]
fn a_fatal_cut_on_the_head_may_behead_and_a_lighter_one_sever_a_limb() {
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let mut target = fighter(1, 0.0, 0.0);
    let arm = Location::Arm(Side::Left);
    // Standing after the hit: the limb hit, never the body.
    assert!(severs(&mut rng, (10, false), &target, arm, &SURE));
    assert!(severs(
        &mut rng,
        (10, false),
        &target,
        Location::Leg(Side::Right),
        &SURE
    ));
    assert!(!severs(
        &mut rng,
        (10, false),
        &target,
        Location::Body,
        &SURE
    ));
    let no_head = CutRules {
        head_hundredths: 0,
        ..SURE
    };
    assert!(!severs(
        &mut rng,
        (10, false),
        &target,
        Location::Head,
        &no_head
    ));
    // Gave up: no limb is cut off a fighter out of the fight.
    target.surrendered = true;
    assert!(!severs(&mut rng, (10, false), &target, arm, &SURE));
    // Brought to 0 HP: the head, by fatal_head_percent.
    target.hp = 0;
    assert!(severs(
        &mut rng,
        (10, false),
        &target,
        Location::Head,
        &no_head
    ));
    let never = CutRules {
        fatal_head_percent: 0,
        ..no_head
    };
    assert!(!severs(
        &mut rng,
        (10, false),
        &target,
        Location::Head,
        &never
    ));
    let beheaded = (0..10_000)
        .filter(|_| severs(&mut rng, (10, false), &target, Location::Head, &CUT))
        .count();
    assert!(beheaded.abs_diff(3_000) < 150, "{beheaded}");
    // Standing, 10 % of the HP: 0.05 % for the head, 0.2 % for a limb.
    let mut target = fighter(1, 0.0, 0.0);
    target.hp = 90;
    let cut = |rng: &mut ChaCha8Rng, part| {
        (0..100_000)
            .filter(|_| severs(rng, (10, false), &target, part, &CUT))
            .count()
    };
    let head = cut(&mut rng, Location::Head);
    assert!(head.abs_diff(50) < 25, "{head}");
    let limb = cut(&mut rng, arm);
    assert!(limb.abs_diff(200) < 50, "{limb}");
}

#[test]
fn a_limb_lost_before_is_a_stump_nothing_is_cut_off() {
    use crate::fighter::injury::severed_limb_wound;

    let mut target = fighter(1, 0.0, 0.0);
    target.condition.injuries = vec![severed_limb_wound(Location::Arm(Side::Left))];
    assert!(target.has_lost(Location::Arm(Side::Left)));
    assert!(!target.has_lost(Location::Arm(Side::Right)));
    let mut rng = ChaCha8Rng::seed_from_u64(4);
    assert!(!severs(
        &mut rng,
        (10, false),
        &target,
        Location::Arm(Side::Left),
        &SURE
    ));
    assert!(severs(
        &mut rng,
        (10, false),
        &target,
        Location::Arm(Side::Right),
        &SURE
    ));
}

#[test]
fn arms_and_legs_are_severed_by_their_weights() {
    let mut rng = ChaCha8Rng::seed_from_u64(4);
    for _ in 0..100 {
        assert!(matches!(
            severed_limb(&mut rng, &landing(1, 1, 1, 0)),
            Location::Arm(_)
        ));
    }
    let left = (0..1000)
        .filter(|_| {
            matches!(
                severed_limb(&mut rng, &landing(0, 0, 1, 1)),
                Location::Arm(Side::Left) | Location::Leg(Side::Left)
            )
        })
        .count();
    assert!(left.abs_diff(500) < 60, "{left}");
}

#[test]
fn hits_land_by_their_weights_and_the_log_tells_where() {
    let mut arena = duel(0.5);
    arena.hits = Some(landing(0, 1, 0, 0));
    play(&mut arena, &[HIT, Action::Wait], 30);
    assert!(arena.log.iter().all(|e| matches!(
        e.kind,
        EventKind::Cast {
            part: Some(Location::Body),
            ..
        }
    )));
    assert!(crate::log::log_text(&arena).contains("damage to the body"));
    // Without rules, no part is drawn.
    let mut arena = duel(0.5);
    play(&mut arena, &[HIT, Action::Wait], 30);
    assert!(
        arena
            .log
            .iter()
            .all(|e| matches!(e.kind, EventKind::Cast { part: None, .. }))
    );
}

#[test]
fn a_clumsy_spell_keeps_its_share_of_the_hit_chance() {
    let (attacker, defender) = (fighter(0, 0.0, 0.0), fighter(1, 0.0, 0.0));
    let mut spell = attacker.spells[0].clone();
    let full = spell_hit_percent(&attacker, &defender.stats, &spell, &ACCURACY);
    assert_eq!(
        full,
        hit_percent(&attacker.stats, &defender.stats, &ACCURACY)
    );
    spell.accuracy_percent = 50;
    let half = spell_hit_percent(&attacker, &defender.stats, &spell, &ACCURACY);
    assert_eq!(half, full / 2);
    // It misses even in an arena that always hits.
    let mut arena = duel(0.5);
    arena.fighters[0].spells[0].accuracy_percent = 0;
    play(&mut arena, &[HIT, Action::Wait], 30);
    assert!(
        arena
            .log
            .iter()
            .all(|e| matches!(e.kind, EventKind::Cast { missed: true, .. }))
    );
}

#[test]
fn a_sure_cut_spell_severs_from_its_second_hit_on_a_target() {
    let mut arena = cutting_duel(CutRules::NEVER, landing(0, 0, 1, 0));
    arena.fighters[0].spells[0].sure_cut_hits = Some(2);
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].cleaving_hits, 1);
    assert_eq!(arena.fighters[1].severed, None);
    play(&mut arena, &[HIT, Action::Wait], 30);
    assert!(matches!(arena.fighters[1].severed, Some(Location::Arm(_))));
    // Never the body, however many hits.
    let mut arena = cutting_duel(CutRules::NEVER, landing(0, 1, 0, 0));
    arena.fighters[0].spells[0].sure_cut_hits = Some(2);
    play(&mut arena, &[HIT, Action::Wait], 61);
    assert_eq!(arena.fighters[1].cleaving_hits, 3);
    assert_eq!(arena.fighters[1].severed, None);
    // The head too, standing.
    let mut rng = ChaCha8Rng::seed_from_u64(5);
    let target = fighter(1, 0.0, 0.0);
    assert!(severs(
        &mut rng,
        (1, true),
        &target,
        Location::Head,
        &CutRules::NEVER
    ));
}

/// `duel(0.5)` where fighter 0's hits land on the body and make it bleed for 3 s,
/// 2 % of the max HP a second.
fn bleeding_duel() -> Arena {
    let mut arena = duel(0.5);
    arena.fighters[0].spells[0].bleed_percent = 100;
    arena.hits = Some(landing(0, 1, 0, 0));
    arena.bleed = BleedRules {
        hp_percent_per_second: 2,
        body_seconds: 3,
        ..BleedRules::NEVER
    };
    arena
}

fn bleeds(arena: &Arena) -> usize {
    let bled = |e: &&Event| {
        matches!(
            e.kind,
            EventKind::Bled {
                fighter: FighterId(1),
                ..
            }
        )
    };
    arena.log.iter().filter(bled).count()
}

#[test]
fn a_bleeding_part_loses_hp_each_second_for_its_time_and_never_bleeds_twice() {
    let mut arena = bleeding_duel();
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100 - HIT_DAMAGE);
    assert!(arena.fighters[1].bleeds(Location::Body));
    play(&mut arena, &[Action::Wait, Action::Wait], 120);
    assert_eq!(arena.fighters[1].hp, 100 - HIT_DAMAGE - 3 * 2);
    assert_eq!(bleeds(&arena), 3);
    let text = crate::log::log_text(&arena);
    assert!(text.contains("fighter 1's body bleeds"));
    assert!(text.contains("fighter 1 bleeds 2 from the body"));
    assert_eq!(arena.fighters[1].effects, Vec::new());
    // The bleeding counts as damage its source dealt.
    assert_eq!(arena.fighters[0].round_damage, HIT_DAMAGE + 6);
    assert_eq!(
        crate::log::Report::new(&arena).fighters[0].damage_dealt,
        HIT_DAMAGE + 6
    );
    // A second hit on the part still bleeding adds no bleeding.
    let mut arena = bleeding_duel();
    play(&mut arena, &[HIT, Action::Wait], 31);
    let afflicted = |e: &&Event| matches!(e.kind, EventKind::Afflicted { .. });
    assert_eq!(arena.log.iter().filter(afflicted).count(), 1);
    // Without bleeding rules, nothing bleeds.
    let mut arena = bleeding_duel();
    arena.bleed = BleedRules::NEVER;
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].effects, Vec::new());
}

#[test]
fn a_bleeding_may_kill() {
    let mut arena = bleeding_duel();
    arena.fighters[1].hp = HIT_DAMAGE + 2;
    play(&mut arena, &[HIT, Action::Wait], 1);
    play(&mut arena, &[Action::Wait, Action::Wait], 30);
    assert!(!arena.fighters[1].is_alive());
    assert!(matches!(
        arena.log.last().map(|e| e.kind),
        Some(EventKind::Death {
            fighter: FighterId(1)
        })
    ));
    assert_eq!(bleeds(&arena), 1);
}

#[test]
fn accuracy_drops_add_up_then_wear_off() {
    let mut arena = duel(0.5);
    arena.fighters[0].spells[0].accuracy_drop = Some(AccuracyDrop {
        percent: 30,
        ticks: 60,
    });
    let before = spell_hit_percent(
        &arena.fighters[1],
        &arena.fighters[0].stats,
        &arena.fighters[1].spells[0],
        &ACCURACY,
    );
    play(&mut arena, &[HIT, Action::Wait], 31);
    // Two hits: 60 % of 30 lost.
    assert_eq!(arena.fighters[1].accuracy(), 12);
    let after = spell_hit_percent(
        &arena.fighters[1],
        &arena.fighters[0].stats,
        &arena.fighters[1].spells[0],
        &ACCURACY,
    );
    assert!(after < before);
    play(&mut arena, &[Action::Wait, Action::Wait], 60);
    assert_eq!(arena.fighters[1].accuracy(), 30);
    assert_eq!(arena.fighters[1].effects, Vec::new());
}

#[test]
fn a_sure_shot_never_misses_even_blinded() {
    let mut arena = duel(0.5).with_accuracy(ACCURACY);
    arena.fighters[1].stats.speed = 300;
    arena.fighters[0].effects.push(Lasting {
        effect: Effect::Blinded { percent: 100 },
        ticks_left: 600,
    });
    let chance = |arena: &Arena| {
        spell_hit_percent(
            &arena.fighters[0],
            &arena.fighters[1].stats,
            &arena.fighters[0].spells[0],
            &arena.accuracy,
        )
    };
    assert_eq!(chance(&arena), ACCURACY.min_percent);
    arena.fighters[0].spells[0].sure_hit = true;
    assert_eq!(chance(&arena), 100);
    play(&mut arena, &[HIT, Action::Wait], 121);
    // Ticks 0, 30, 60, 90 and 120: five hits, none missed.
    assert_eq!(arena.fighters[1].hp, 100 - 5 * HIT_DAMAGE);
}

#[test]
fn a_spell_with_an_area_hits_everyone_around_its_target_but_the_caster_s_ally() {
    let mut fighters = vec![
        fighter(0, 5.0, 5.0),
        fighter(1, 10.0, 5.0),
        fighter(2, 11.5, 5.0),
        fighter(3, 13.0, 5.0),
        fighter(4, 10.0, 6.5),
    ];
    let spell = &mut fighters[0].spells[0];
    (spell.range, spell.reach, spell.area) = (Range::Ranged, 10.0, 2.0);
    let mut arena = Arena::new(20.0, 20.0, fighters, 0);
    arena.pacts.push((FighterId(0), FighterId(4)));
    let wait = Action::Wait;
    play(&mut arena, &[HIT, wait, wait, wait, wait], 1);
    let hp: Vec<u32> = arena.fighters.iter().map(|f| f.hp).collect();
    assert_eq!(hp, [100, 90, 90, 100, 100]);
    let report = crate::log::Report::new(&arena);
    assert_eq!(report.fighters[0].spells_cast, 1);
    assert_eq!(report.fighters[0].damage_dealt, 20);
}

#[test]
fn a_fighter_that_lost_a_limb_is_out_alive_and_never_hit_again() {
    let mut arena = cutting_duel(SURE, landing(0, 0, 1, 1));
    play(&mut arena, &[HIT, HIT_BACK], 1);
    let out = &arena.fighters[1];
    assert!(matches!(
        out.severed,
        Some(Location::Arm(_) | Location::Leg(_))
    ));
    assert!(out.is_alive() && !out.is_fighting() && !out.surrendered);
    assert_eq!(out.hp, 100 - HIT_DAMAGE);
    assert!(arena.is_over());
    assert!(matches!(
        arena.log.last().map(|e| e.kind),
        Some(EventKind::Sever { fighter: FighterId(1), part }) if Some(part) == out.severed
    ));
    // The limb the hit landed on.
    assert!(arena.log.iter().any(|e| matches!(
        e.kind,
        EventKind::Cast { target: FighterId(1), part, .. } if part == out.severed
    )));
    // Not a single stun: the cut took it out first.
    assert_eq!(out.stuns, 0);
    let report = crate::log::Report::new(&arena);
    assert_eq!(report.winner, Some(FighterId(0)));
    assert_eq!(report.fighters[1].severed, out.severed);
    assert!(crate::log::log_text(&arena).contains("fighter 1 loses its "));
}

#[test]
fn a_blow_that_would_kill_a_fighter_on_the_run_strikes_it_down_unless_lethal() {
    let run = |lethal: u32| {
        let mut arena = cutting_duel(SURE, landing(1, 0, 0, 0));
        arena.flee_lethal_percent = lethal;
        arena.fighters[1].hp = HIT_DAMAGE / 2;
        arena.fighters[1].fleeing = true;
        play(&mut arena, &[HIT, Action::Wait], 1);
        arena
    };
    // Spared: left at 1 HP, out of the fight alive, given up, its head kept.
    let arena = run(0);
    let down = &arena.fighters[1];
    assert_eq!((down.hp, down.severed), (1, None));
    assert!(down.surrendered && !down.fleeing && !down.is_fighting());
    assert_eq!(
        arena.log.last().map(|e| e.kind),
        Some(EventKind::Surrender {
            fighter: FighterId(1)
        })
    );
    // Lethal: the fatal blow, as for anyone.
    let dead = &run(100).fighters[1];
    assert_eq!((dead.hp, dead.severed), (0, Some(Location::Head)));
    // A fighter not on the run is never spared.
    let mut arena = duel(0.5);
    arena.flee_lethal_percent = 0;
    arena.fighters[1].hp = HIT_DAMAGE / 2;
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert!(!arena.fighters[1].is_alive());
}

#[test]
fn a_beheading_kills_even_a_light_hit() {
    let mut arena = cutting_duel(SURE, landing(1, 0, 0, 0));
    // A threshold the hit crosses: the beheaded did not give up, it died.
    arena.fighters[1].surrender_hp = 95;
    play(&mut arena, &[HIT, Action::Wait], 1);
    let dead = &arena.fighters[1];
    assert_eq!((dead.hp, dead.severed), (0, Some(Location::Head)));
    assert!(!dead.surrendered);
    let kinds: Vec<EventKind> = arena.log.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds[1..],
        [
            EventKind::Sever {
                fighter: FighterId(1),
                part: Location::Head
            },
            EventKind::Death {
                fighter: FighterId(1)
            },
        ]
    );
    assert!(crate::log::log_text(&arena).contains("fighter 1 is beheaded"));
}

#[test]
fn only_cutting_hits_sever() {
    // The test spell is blunt.
    let mut arena = duel(0.5);
    arena.cut = SURE;
    arena.hits = Some(landing(1, 0, 1, 1));
    play(&mut arena, &[HIT, Action::Wait], 150);
    assert_eq!(arena.fighters[1].severed, None);
    // Without cut rules, a cutting hit severs nothing either, nor one on the body.
    for (cut, hits) in [
        (CutRules::NEVER, landing(1, 0, 1, 1)),
        (SURE, landing(0, 1, 0, 0)),
    ] {
        let mut arena = cutting_duel(cut, hits);
        play(&mut arena, &[HIT, Action::Wait], 150);
        assert_eq!(arena.fighters[1].severed, None);
        assert_eq!(arena.fighters[1].hp, 100 - 5 * HIT_DAMAGE);
    }
}

#[test]
fn without_stun_rules_nobody_is_stunned() {
    let mut arena = duel(0.5);
    play(&mut arena, &[HIT, Action::Wait], 150);
    assert_eq!(arena.fighters[1].stuns, 0);
    assert_eq!(arena.fighters[1].hp, 100 - 5 * HIT_DAMAGE);
}

#[test]
fn hp_stop_at_zero() {
    let mut f = fighter(0, 5.0, 5.0);
    f.take_damage(30);
    assert_eq!(f.hp, 70);
    f.take_damage(1000);
    assert_eq!(f.hp, 0);
    assert!(!f.is_alive());
}

#[test]
fn stays_inside_the_arena() {
    let mut arena = Arena::new(10.0, 10.0, vec![fighter(0, 5.0, 5.0)], 0);
    play(&mut arena, &[Action::Move(Vec2::new(-1.0, 1.0))], 300);
    assert_eq!(arena.fighters[0].position, Vec2::new(RADIUS, 10.0 - RADIUS));
}

/// A 20 m floor, nothing on it.
fn floor_of() -> ArenaLayout {
    ArenaLayout {
        width: 20.0,
        height: 20.0,
        speed_percent: 100,
        pillars: Vec::new(),
        door: Vec2::new(10.0, 0.0),
    }
}

/// A thrower (`test_thrower`) 0.5 m from a test fighter, on a floor of `element`.
fn throwing_duel(element: Option<Element>) -> Arena {
    let fighters = vec![test_thrower(0, 5.0, 5.0), fighter(1, 6.5, 5.0)];
    let arena = Arena::new(20.0, 20.0, fighters, 0);
    match element {
        Some(element) => arena.with_layout(&floor_of(), element),
        None => arena,
    }
}

const GATHER: Action = Action::Cast {
    spell: 1,
    target: FighterId(0),
};
const THROW: Action = Action::Cast {
    spell: 2,
    target: FighterId(1),
};

#[test]
fn a_fighter_gathers_the_floor_s_element_up_to_its_max_and_throws_it() {
    let mut arena = throwing_duel(Some(Element::Stone));
    play(&mut arena, &[GATHER, Action::Wait], 31);
    // Twice 3, kept to 4; 5 endurance each time.
    assert_eq!(arena.fighters[0].elements.current, 4);
    assert_eq!(arena.fighters[0].endurance.current, 40);
    assert_eq!(arena.fighters[1].hp, 100);
    let text = crate::log::log_text(&arena);
    assert!(text.contains("fighter 0 casts Récolte: 3 elements gathered"));
    assert!(text.contains("fighter 0 casts Récolte: 1 elements gathered"));
    let throw = arena.fighters[0].spells[2].clone();
    assert_eq!((throw.power, throw.damage_kind), (200, DamageKind::Blunt));
    // Thrown at the next decision, tick 36.
    play(&mut arena, &[THROW, Action::Wait], 6);
    let damage = spell_damage(&arena.fighters[0].stats, &arena.fighters[1].stats, &throw);
    assert_eq!(arena.fighters[1].hp, 100 - damage);
    // Both costs paid.
    assert_eq!(arena.fighters[0].elements.current, 2);
    assert_eq!(arena.fighters[0].endurance.current, 35);
}

#[test]
fn a_throw_needs_all_its_costs_and_a_gathering_a_floor_with_an_element() {
    // No elements gathered yet.
    let mut arena = throwing_duel(Some(Element::Stone));
    play(&mut arena, &[THROW, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100);
    // Elements, but no endurance.
    let mut arena = throwing_duel(Some(Element::Stone));
    arena.fighters[0].elements.current = 2;
    arena.fighters[0].endurance.current = 4;
    play(&mut arena, &[THROW, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100);
    // Nothing to gather, nor anyone to gather on but oneself.
    let mut arena = throwing_duel(None);
    play(&mut arena, &[GATHER, Action::Wait], 1);
    assert_eq!(arena.fighters[0].elements.current, 0);
    assert_eq!(arena.fighters[0].endurance.current, 50);
    let mut arena = throwing_duel(Some(Element::Stone));
    let aimed = Action::Cast {
        spell: 1,
        target: FighterId(1),
    };
    play(&mut arena, &[aimed, Action::Wait], 1);
    assert_eq!(arena.fighters[0].elements.current, 0);
    assert_eq!(arena.log, Vec::new());
}

#[test]
fn thrown_sand_takes_accuracy_off() {
    let mut arena = throwing_duel(Some(Element::Sand));
    assert_eq!(arena.fighters[0].spells[2].power, 50);
    arena.fighters[0].elements.current = 2;
    play(&mut arena, &[THROW, Action::Wait], 1);
    assert!(arena.fighters[1].hp < 100);
    assert_eq!(arena.fighters[1].accuracy(), 24);
}

const POISON: PoisonData = PoisonData {
    hp_percent_per_second: 1,
    seconds: 2,
};
const HOLD: TrapData = TrapData {
    ticks: 45,
    damage_percent: 0,
};

#[test]
fn a_throw_hits_with_all_the_effects_of_its_floor_s_element() {
    let mut thrower = test_thrower(0, 5.0, 5.0);
    let kelp = crate::design_data::Thrown {
        power: 40,
        damage_kind: DamageKind::Neutral,
        accuracy_drop: None,
        bleed_percent: 30,
        poison: Some(POISON),
        hold: Some(HOLD),
        ignores_shield: true,
    };
    thrower.spells[2].thrown.insert(Element::Kelp, kelp);
    let arena = Arena::new(20.0, 20.0, vec![thrower], 0).with_layout(&floor_of(), Element::Kelp);
    let s = &arena.fighters[0].spells[2];
    assert_eq!(
        (s.power, s.bleed_percent, s.poison, s.hold, s.ignores_shield),
        (40, 30, Some(POISON), Some(HOLD), true)
    );
}

#[test]
fn a_held_and_poisoned_target_stays_held_while_its_poison_takes_hp() {
    let mut arena = throwing_duel(None);
    let throw = &mut arena.fighters[0].spells[2];
    (throw.power, throw.poison, throw.hold) = (50, Some(POISON), Some(HOLD));
    arena.fighters[0].elements.current = 2;
    play(&mut arena, &[THROW, Action::Wait], 1);
    let hit = arena.fighters[1].hp;
    assert!(hit < 100);
    assert_eq!(arena.fighters[1].trapped(), Some(0));
    // The poison's first second does not free it.
    play(&mut arena, &[Action::Wait, Action::Wait], 30);
    assert_eq!(arena.fighters[1].hp, hit - 1);
    assert!(!arena.fighters[1].is_free());
    play(&mut arena, &[Action::Wait, Action::Wait], 30);
    assert_eq!(arena.fighters[1].hp, hit - 2);
    assert!(arena.fighters[1].is_free());
    assert_eq!(arena.fighters[1].effects, []);
    let poisoned = |e: &&Event| matches!(e.kind, EventKind::Poisoned { damage: 1, .. });
    assert_eq!(arena.log.iter().filter(poisoned).count(), 2);
}

#[test]
fn a_throw_that_ignores_shields_hits_a_shielded_target_harder() {
    let lost = |ignores_shield| {
        let mut arena = throwing_duel(None);
        arena.fighters[0].spells[2].power = 100;
        arena.fighters[0].spells[2].ignores_shield = ignores_shield;
        arena.fighters[0].elements.current = 2;
        arena.fighters[1].stats.ranged_defense = 100;
        arena.fighters[1].shield_percent = 200;
        play(&mut arena, &[THROW, Action::Wait], 1);
        100 - arena.fighters[1].hp
    };
    // 10 × 100 / (100 + 100), then / (100 + 50).
    assert_eq!((lost(false), lost(true)), (5, 7));
}

const PIERCE: PierceRules = PierceRules {
    defense_ignored_percent: 50,
    paralyse_hundredths: 500,
    ticks: 30,
};

/// `duel(0.5)` where fighter 0 strikes with a piercing weapon, following `rules`.
fn piercing_duel(rules: PierceRules) -> Arena {
    let mut arena = duel(0.5);
    arena.fighters[0].spells[0].damage_kind = DamageKind::Piercing;
    arena.pierce = rules;
    arena
}

#[test]
fn a_piercing_hit_goes_through_its_share_of_the_defense() {
    let lost = |defense, defense_ignored_percent, kind| {
        let mut arena = piercing_duel(PierceRules {
            defense_ignored_percent,
            ..PierceRules::NEVER
        });
        arena.fighters[0].stats.melee_attack = 60;
        arena.fighters[0].spells[0].damage_kind = kind;
        arena.fighters[1].stats.melee_defense = defense;
        play(&mut arena, &[HIT, Action::Wait], 1);
        100 - arena.fighters[1].hp
    };
    let pierced = |defense, ignored| lost(defense, ignored, DamageKind::Piercing);
    // 60 × 100 / (100 + 100), then / (100 + 50), then / 100.
    assert_eq!(
        (pierced(100, 0), pierced(100, 50), pierced(100, 100)),
        (30, 40, 60)
    );
    assert_eq!((pierced(0, 0), pierced(0, 50)), (60, 60));
    assert_eq!(lost(100, 50, DamageKind::Cutting), 30);
}

#[test]
fn a_piercing_hit_goes_through_ranged_defense_and_shields_too() {
    let mut target = fighter(1, 0.0, 0.0);
    (target.stats.melee_defense, target.stats.ranged_defense) = (80, 40);
    target.shield_percent = 200;
    let mut spell = target.spells[0].clone();
    spell.damage_kind = DamageKind::Piercing;
    let defenses = |spell: &crate::design_data::SpellData| {
        let stats = target.stats_against(spell, &PIERCE);
        (stats.melee_defense, stats.ranged_defense)
    };
    assert_eq!(defenses(&spell), (40, 20));
    spell.ignores_shield = true;
    assert_eq!(defenses(&spell), (20, 10));
}

#[test]
fn a_piercing_mine_goes_through_the_defense_as_a_hit_does() {
    let hp = |trap| {
        let mut arena = mining(600);
        arena.pierce = PierceRules {
            defense_ignored_percent: 100,
            ..PierceRules::NEVER
        };
        let spell = &mut arena.fighters[0].spells[0];
        spell.damage_kind = DamageKind::Piercing;
        spell.trap = trap;
        arena.fighters[1].stats.melee_defense = 100;
        arena.fighters[1].stats.ranged_defense = 100;
        play(&mut arena, &[LAY, Action::Wait, Action::Wait], 31);
        arena.fighters[1].hp
    };
    // 10 × 100 / 100 instead of / 200.
    assert_eq!((hp(None), hp(Some(HOLD))), (90, 90));
}

#[test]
fn only_piercing_hits_paralyse_the_heavier_the_more() {
    // 100 HP: 10 damage is a tenth of them.
    let mut target = fighter(1, 0.0, 0.0);
    let chance = |damage, kind, target: &Fighter| paralyse_chance(damage, kind, target, &PIERCE);
    assert_eq!(chance(10, DamageKind::Piercing, &target), 500);
    assert_eq!(chance(20, DamageKind::Piercing, &target), 1000);
    assert_eq!(chance(1000, DamageKind::Piercing, &target), 10_000);
    for kind in [DamageKind::Blunt, DamageKind::Cutting, DamageKind::Neutral] {
        assert_eq!(chance(20, kind, &target), 0);
    }
    assert_eq!(
        stun_chance(20, (DamageKind::Piercing, 100), &target, &STUN),
        0
    );
    target.effects.push(Lasting {
        effect: Effect::Paralysed,
        ticks_left: 1,
    });
    assert_eq!(chance(20, DamageKind::Piercing, &target), 0);
}

#[test]
fn a_paralysed_fighter_neither_moves_nor_strikes_but_is_hit_until_it_wears_off() {
    let mut arena = piercing_duel(PierceRules {
        paralyse_hundredths: 10_000,
        ticks: 60,
        ..PIERCE
    });
    let paralysed = EventKind::Afflicted {
        fighter: FighterId(1),
        effect: Effect::Paralysed,
    };
    let away = Action::Move(Vec2::new(1.0, 0.0));
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.log.last().map(|e| e.kind), Some(paralysed));
    assert!(crate::log::log_text(&arena).contains("fighter 1 is paralysed"));
    let (hp, position) = (arena.fighters[1].hp, arena.fighters[1].position);
    assert!(arena.fighters[1].is_standing() && !arena.fighters[1].is_free());
    // The second hit, at tick 30, lands and neither frees it nor paralyses it anew.
    play(&mut arena, &[HIT, HIT_BACK], 30);
    play(&mut arena, &[Action::Wait, away], 29);
    assert!(arena.fighters[1].hp < hp);
    assert_eq!(arena.fighters[0].hp, 100);
    assert_eq!(arena.fighters[1].position, position);
    assert!(arena.fighters[1].paralysed());
    assert_eq!(arena.log.iter().filter(|e| e.kind == paralysed).count(), 1);
    play(&mut arena, &[Action::Wait, away], 2 * TICKS_PER_DECISION);
    assert!(arena.fighters[1].is_free());
    assert_ne!(arena.fighters[1].position, position);
}

#[test]
fn a_hit_that_kills_or_makes_give_up_paralyses_nobody() {
    for surrender_hp in [0, 99] {
        let mut arena = piercing_duel(PierceRules {
            paralyse_hundredths: 10_000,
            ..PIERCE
        });
        let target = &mut arena.fighters[1];
        target.surrender_hp = surrender_hp;
        if surrender_hp == 0 {
            target.hp = 1;
        }
        play(&mut arena, &[HIT, Action::Wait], 1);
        assert!(!arena.fighters[1].is_fighting());
        assert_eq!(arena.fighters[1].effects, []);
    }
}

const MINES: MineRules = MineRules {
    arm_ticks: 30,
    life_ticks: 300,
    radius: 0.3,
    blast_radius: 1.5,
    max_per_fighter: 1,
};
const LAY: Action = Action::Cast {
    spell: 0,
    target: FighterId(1),
};

/// Fighter 0, its strike made a mine spell reaching 20 m, ready again after
/// `cooldown` ticks, aims at fighter 1, 4 m away; fighter 2 stands just behind it.
fn mining(cooldown: u32) -> Arena {
    let fighters = vec![
        fighter(0, 5.0, 5.0),
        fighter(1, 10.0, 5.0),
        fighter(2, 11.0, 5.0),
    ];
    let mut arena = Arena::new(20.0, 20.0, fighters, 0);
    arena.mine_rules = MINES;
    let spell = &mut arena.fighters[0].spells[0];
    (spell.mine, spell.range, spell.reach, spell.cooldown) = (true, Range::Ranged, 20.0, cooldown);
    arena
}

#[test]
fn a_mine_falls_at_its_target_s_feet_and_blasts_on_everyone_around_once_armed() {
    let mut arena = mining(600);
    let actions = [LAY, Action::Wait, Action::Wait];
    play(&mut arena, &actions, 1);
    assert_eq!(arena.mines.len(), 1);
    assert_eq!(arena.mines[0].position, Vec2::new(10.0, 5.0));
    assert_eq!(arena.fighters[0].endurance.current, 40);
    play(&mut arena, &actions, 29);
    assert_eq!(arena.fighters[1].hp, 100, "not armed yet");
    play(&mut arena, &actions, 1);
    assert_eq!(arena.mines, Vec::new());
    // Ranged 10 against 10, power 100: 10 to both, nothing to the layer, 5 m off.
    let hp: Vec<u32> = arena.fighters.iter().map(|f| f.hp).collect();
    assert_eq!(hp, [100, 90, 90]);
    assert_eq!(crate::log::Report::new(&arena).fighters[0].damage_dealt, 20);
    let text = crate::log::log_text(&arena);
    assert!(text.contains("fighter 0 casts Coup: a mine is laid"));
    assert!(text.contains("fighter 0's Coup blasts: fighter 2 takes 10 damage"));
}

#[test]
fn of_two_mines_killing_each_other_s_layer_on_one_tick_only_the_first_laid_blasts() {
    let mut fighters = vec![fighter(0, 5.0, 5.0), fighter(1, 10.0, 5.0)];
    for f in &mut fighters {
        f.spells[0].mine = true;
        f.hp = 5;
    }
    let mut arena = Arena::new(20.0, 20.0, fighters, 0);
    arena.mine_rules = MINES;
    let under = |owner: u32, x| Mine {
        position: Vec2::new(x, 5.0),
        owner: FighterId(owner),
        spell: 0,
        armed_at: 0,
        gone_at: 300,
    };
    arena.mines = vec![under(1, 5.0), under(0, 10.0)];
    play(&mut arena, &[Action::Wait, Action::Wait], 1);
    assert!(arena.is_over());
    assert_eq!(
        arena.fighters.iter().map(|f| f.hp).collect::<Vec<_>>(),
        [0, 5]
    );
    assert_eq!(arena.mines, vec![under(0, 10.0)]);
}

#[test]
fn an_untouched_mine_is_gone_in_time_and_a_new_one_takes_the_oldest_s_place() {
    let mut arena = mining(60);
    let away = Action::Move(Vec2::new(1.0, 0.0));
    arena.fighters.pop();
    // Laid at tick 0, then at tick 60 where fighter 1 walked to.
    play(&mut arena, &[LAY, away], 61);
    assert_eq!(arena.mines.len(), 1);
    assert!(arena.mines[0].position.x > 15.0);
    play(&mut arena, &[Action::Wait, away], 299);
    assert_eq!(arena.mines.len(), 1);
    play(&mut arena, &[Action::Wait, away], 1);
    assert_eq!(arena.mines, Vec::new());
    assert!(
        !arena
            .log
            .iter()
            .any(|e| matches!(e.kind, EventKind::Blast { .. }))
    );
}

#[test]
fn a_second_mine_falls_aside_out_of_the_first_s_blast_inside_the_walls() {
    for (target_y, second_y) in [(5.0, 6.8), (19.4, 17.6)] {
        let mut arena = mining(600);
        arena.mine_rules.max_per_fighter = 2;
        arena.fighters[0].spells[0].blows = 2;
        // Across a line along x: aside is along y.
        arena.fighters[0].position.y = target_y;
        arena.fighters[1].position.y = target_y;
        play(&mut arena, &[LAY, Action::Wait, Action::Wait], 1);
        let positions: Vec<Vec2> = arena.mines.iter().map(|m| m.position).collect();
        assert_eq!(positions[0], Vec2::new(10.0, target_y));
        assert_eq!(positions[1].x, 10.0);
        assert!((positions[1].y - second_y).abs() < 1e-9, "{positions:?}");
    }
}

/// [`mining`] with a trap holding for 3 s, taking 50 % more damage.
fn trapping() -> Arena {
    let mut arena = mining(600);
    arena.fighters[0].spells[0].trap = Some(TrapData {
        ticks: 90,
        damage_percent: 50,
    });
    arena
}

#[test]
fn a_trap_unseen_by_others_holds_who_steps_on_it_until_a_hit_frees_it() {
    let mut arena = trapping();
    let wait = Action::Wait;
    play(&mut arena, &[LAY, wait, wait], 1);
    assert_eq!(arena.mines.len(), 1);
    // Its layer walks around it, the others do not see it.
    assert_eq!(arena.obstacles(FighterId(0)).len(), 1);
    assert_eq!(arena.obstacles(FighterId(1)), Vec::new());
    play(&mut arena, &[wait, wait, wait], 29);
    assert_eq!(arena.fighters[1].trapped(), None, "not armed yet");
    play(&mut arena, &[wait, wait, wait], 1);
    // It bites the one on it alone, 1 m away from fighter 2.
    let hp: Vec<u32> = arena.fighters.iter().map(|f| f.hp).collect();
    assert_eq!(hp, [100, 90, 100]);
    assert_eq!(arena.fighters[1].trapped(), Some(50));
    assert_eq!(arena.mines, Vec::new());
    // Held: it neither moves nor strikes back.
    let position = arena.fighters[1].position;
    let away = Action::Move(Vec2::new(1.0, 0.0));
    play(&mut arena, &[wait, away, wait], 60);
    assert_eq!(arena.fighters[1].position, position);
    // Tick 96: fighter 2 hits it for 10, 50 % more, which frees it.
    play(&mut arena, &[wait, away, HIT], 6);
    assert_eq!(arena.fighters[1].hp, 90 - 15);
    assert_eq!(arena.fighters[1].trapped(), None);
    assert!(arena.log.iter().any(|e| e.kind
        == EventKind::Freed {
            fighter: FighterId(1)
        }));
    play(&mut arena, &[wait, away, HIT], 30);
    assert_eq!(arena.fighters[1].hp, 90 - 15 - 10);
    assert_ne!(arena.fighters[1].position, position);
    let text = crate::log::log_text(&arena);
    assert!(text.contains("fighter 0 casts Coup: a trap is laid"));
    assert!(text.contains("fighter 0's Coup snaps: fighter 1 takes 10 damage"));
    assert!(text.contains("fighter 1 is caught in a trap, taking 50 % more damage"));
    assert!(text.contains("fighter 1 is out of the trap"));
}

#[test]
fn a_trap_lets_its_fighter_go_in_time() {
    let mut arena = trapping();
    arena.fighters.pop();
    let wait = Action::Wait;
    play(&mut arena, &[LAY, wait], 31);
    assert_eq!(arena.fighters[1].trapped(), Some(50));
    play(&mut arena, &[wait, wait], 89);
    assert_eq!(arena.fighters[1].trapped(), Some(50));
    play(&mut arena, &[wait, wait], 1);
    assert_eq!(arena.fighters[1].trapped(), None);
    assert_eq!(arena.fighters[1].effects, Vec::new());
    assert_eq!(
        arena.log.last().map(|e| e.kind),
        Some(EventKind::Freed {
            fighter: FighterId(1)
        })
    );
}

fn pillar(x: f64, y: f64, radius: f64) -> Pillar {
    Pillar { x, y, radius }
}

#[test]
fn sand_slows_fighters_down() {
    let floor = ArenaLayout {
        width: 20.0,
        height: 20.0,
        speed_percent: 50,
        pillars: Vec::new(),
        door: Vec2::new(10.0, 0.0),
    };
    let mut arena =
        Arena::new(1.0, 1.0, vec![fighter(0, 5.0, 5.0)], 0).with_layout(&floor, Element::Sand);
    assert_eq!((arena.width, arena.height), (20.0, 20.0));
    play(&mut arena, &[Action::Move(Vec2::new(1.0, 0.0))], 30);
    // Speed 30 → 3 m/s, halved, for one second.
    assert!((arena.fighters[0].position.x - 6.5).abs() < 1e-9);
}

#[test]
fn a_fighter_giving_up_runs_out_through_the_nearest_door() {
    let mut arena = Arena::new(20.0, 20.0, vec![fighter(0, 10.0, 17.0)], 0)
        .with_layout(&floor_of(), Element::Sand);
    assert_eq!(
        arena.doors(),
        vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)]
    );
    arena.fighters[0].fleeing = true;
    play(&mut arena, &[Action::Wait], 30);
    assert!(arena.fighters[0].position.y > 17.0);
    assert_eq!(
        arena.log.last().map(|e| e.kind),
        Some(EventKind::Surrender {
            fighter: FighterId(0)
        })
    );
}

#[test]
fn a_fighter_cannot_walk_through_a_pillar() {
    let mut arena = Arena::new(20.0, 20.0, vec![fighter(0, 5.0, 5.0)], 0);
    arena.pillars = vec![pillar(8.0, 5.0, 1.0)];
    play(&mut arena, &[Action::Move(Vec2::new(1.0, 0.0))], 60);
    let position = arena.fighters[0].position;
    assert!(
        (position.x - (8.0 - 1.0 - RADIUS)).abs() < 1e-9,
        "{position:?}"
    );
}

#[track_caller]
fn assert_at(f: &Fighter, x: f64, y: f64) {
    let gap = libm::hypot(f.position.x - x, f.position.y - y);
    assert!(gap < 1e-9, "{:?}, expected ({x}, {y})", f.position);
}

#[test]
fn a_fighter_on_the_run_goes_round_those_still_fighting_only() {
    let way = |surrendered| {
        let fighters = vec![fighter(0, 10.0, 15.0), fighter(1, 10.2, 17.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0).with_layout(&floor_of(), Element::Sand);
        arena.fighters[0].fleeing = true;
        arena.fighters[1].surrendered = surrendered;
        run_for_the_door(&mut arena);
        arena.fighters[0].action
    };
    let straight = Action::Move(Vec2::new(0.0, 5.0));
    assert_eq!(way(true), straight);
    assert!(matches!(way(false), Action::Move(d) if d.x < 0.0 && d.y > 0.0));
}

#[test]
fn a_run_ends_a_meter_from_a_door_or_on_the_last_tick() {
    let out = |y, tick| {
        let mut arena = Arena::new(20.0, 20.0, vec![fighter(0, 10.0, y)], 0)
            .with_layout(&floor_of(), Element::Sand)
            .with_max_ticks(10);
        arena.fighters[0].fleeing = true;
        arena.tick = tick;
        escape(&mut arena);
        arena.fighters[0].surrendered
    };
    assert!(out(19.0, 0));
    assert!(!out(18.0, 0));
    assert!(!out(10.0, 8));
    assert!(out(10.0, 9));
}

#[test]
fn fear_and_the_ground_change_the_step_of_a_fighter_whatever_its_direction() {
    let step = |fleeing, direction| {
        let mut arena = Arena::new(20.0, 20.0, vec![fighter(0, 5.0, 5.0)], 0);
        (arena.speed_percent, arena.flee_speed_percent) = (50, 150);
        arena.fighters[0].fleeing = fleeing;
        arena.fighters[0].action = Action::Move(direction);
        move_fighters(&mut arena);
        arena.fighters.remove(0)
    };
    // Speed 30: 0.1 m a tick, halved by the ground; half as much again out of fear.
    let aside = Vec2::new(3.0, 4.0);
    assert_at(&step(false, aside), 5.03, 5.04);
    assert_at(&step(true, aside), 5.045, 5.06);
    assert_at(&step(false, Vec2::new(0.0, 0.0)), 5.0, 5.0);
}

/// Two fighters whose centers are 0.5 m apart, (0.3, 0.4), once `change`d then pushed
/// apart.
fn pushed(change: impl Fn(&mut [Fighter])) -> Vec<Fighter> {
    let fighters = vec![fighter(0, 5.0, 5.0), fighter(1, 5.3, 5.4)];
    let mut arena = Arena::new(20.0, 20.0, fighters, 0);
    change(&mut arena.fighters);
    separate(&mut arena);
    arena.fighters
}

#[test]
fn overlapping_fighters_are_pushed_apart_along_the_line_between_them() {
    // 0.5 m too close: half of it each.
    let both = pushed(|_| ());
    assert_at(&both[0], 4.85, 4.8);
    assert_at(&both[1], 5.45, 5.6);
    // One down does not move, whichever comes first.
    let second_down = pushed(|f| f[1].stunned_ticks = 10);
    assert_at(&second_down[0], 4.7, 4.6);
    assert_at(&second_down[1], 5.3, 5.4);
    let first_down = pushed(|f| f[0].stunned_ticks = 10);
    assert_at(&first_down[0], 5.0, 5.0);
    assert_at(&first_down[1], 5.6, 5.8);
    // On the same spot: along x.
    let same = pushed(|f| f[1].position = f[0].position);
    assert_at(&same[0], 4.5, 5.0);
    assert_at(&same[1], 5.5, 5.0);
}

#[test]
fn a_fighter_out_of_the_fight_or_alone_pushes_nobody() {
    for out in 0..2 {
        let left = pushed(|f| f[out].surrendered = true);
        assert_at(&left[0], 5.0, 5.0);
        assert_at(&left[1], 5.3, 5.4);
    }
    // Not by a rounding either.
    let mut arena = Arena::new(20.0, 20.0, vec![fighter(0, 0.1, 5.0)], 0);
    separate(&mut arena);
    assert_eq!(arena.fighters[0].position, Vec2::new(0.1, 5.0));
}

#[test]
fn a_fighter_in_a_pillar_is_pushed_out_to_its_nearest_edge() {
    let out_of = |x, y| {
        let mut arena = Arena::new(20.0, 20.0, vec![fighter(0, x, y)], 0);
        arena.pillars = vec![pillar(10.0, 10.0, 1.0)];
        keep_inside(&mut arena);
        arena.fighters.remove(0)
    };
    // 1.5 m from the center, along (0.6, 0.8); along x from the center itself.
    assert_at(&out_of(10.3, 10.4), 10.9, 11.2);
    assert_at(&out_of(10.0, 10.0), 11.5, 10.0);
}

#[test]
fn a_pillar_blocks_a_shot_but_not_one_beside_it() {
    let pillars = [pillar(10.0, 10.0, 1.0)];
    assert!(shot_blocked(
        &pillars,
        Vec2::new(3.0, 10.0),
        Vec2::new(17.0, 10.0)
    ));
    assert!(shot_blocked(
        &pillars,
        Vec2::new(3.0, 9.5),
        Vec2::new(17.0, 10.5)
    ));
    assert!(!shot_blocked(
        &pillars,
        Vec2::new(3.0, 12.0),
        Vec2::new(17.0, 12.0)
    ));
    // Both on the same side, the pillar behind one of them.
    assert!(!shot_blocked(
        &pillars,
        Vec2::new(3.0, 10.0),
        Vec2::new(8.0, 10.0)
    ));
    assert!(!shot_blocked(
        &[],
        Vec2::new(3.0, 10.0),
        Vec2::new(17.0, 10.0)
    ));
}

#[test]
fn a_ranged_spell_does_not_go_through_a_pillar() {
    let mut fighters = vec![fighter(0, 5.0, 5.0), fighter(1, 9.0, 5.0)];
    fighters[0].spells[0].range = Range::Ranged;
    fighters[0].spells[0].reach = 10.0;
    let mut arena = Arena::new(20.0, 20.0, fighters, 0);
    arena.pillars = vec![pillar(7.0, 5.0, 0.5)];
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100);
    arena.pillars.clear();
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100 - HIT_DAMAGE);
}

#[test]
fn a_spell_over_obstacles_flies_over_a_pillar() {
    let mut fighters = vec![fighter(0, 5.0, 5.0), fighter(1, 9.0, 5.0)];
    let spell = &mut fighters[0].spells[0];
    (spell.range, spell.reach, spell.over_obstacles) = (Range::Ranged, 10.0, true);
    let mut arena = Arena::new(20.0, 20.0, fighters, 0);
    arena.pillars = vec![pillar(7.0, 5.0, 0.5)];
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100 - HIT_DAMAGE);
}

#[test]
fn the_way_goes_straight_or_around_the_pillar_in_the_way() {
    let (from, to) = (Vec2::new(3.0, 10.0), Vec2::new(17.0, 11.0));
    assert_eq!(path_direction(&[], from, to), Vec2::new(14.0, 1.0));
    // Behind the fighter, or off the way: straight.
    let behind = [pillar(1.5, 10.0, 0.4)];
    assert_eq!(path_direction(&behind, from, to), Vec2::new(14.0, 1.0));
    let aside = [pillar(10.0, 15.0, 1.0)];
    assert_eq!(path_direction(&aside, from, to), Vec2::new(14.0, 1.0));
    // In the way, the target a little above it: round its top, clear of its edge.
    let center = pillar(10.0, 10.0, 1.0);
    let way = path_direction(&[center], from, to);
    assert!(way.x > 0.0 && way.y > 0.0, "{way:?}");
    let ahead = Vec2::new(from.x + way.x * 10.0, from.y + way.y * 10.0);
    let closest = segment_distance(Vec2::new(center.x, center.y), from, ahead);
    assert!(closest >= center.radius + RADIUS, "{closest}");
}

#[test]
fn fighters_facing_each_other_across_a_pillar_go_round_the_same_way() {
    let pillars = [pillar(10.0, 10.0, 1.0)];
    let (a, b) = (Vec2::new(3.0, 10.0), Vec2::new(17.0, 10.0));
    let (from_a, from_b) = (
        path_direction(&pillars, a, b),
        path_direction(&pillars, b, a),
    );
    assert!(from_a.y > 0.0 && from_b.y > 0.0, "{from_a:?} {from_b:?}");
    let (c, d) = (Vec2::new(10.0, 3.0), Vec2::new(10.0, 17.0));
    let (from_c, from_d) = (
        path_direction(&pillars, c, d),
        path_direction(&pillars, d, c),
    );
    assert!(from_c.x > 0.0 && from_d.x > 0.0, "{from_c:?} {from_d:?}");
}

fn draws(arena: &mut Arena) -> [u64; 4] {
    std::array::from_fn(|_| arena.rng.next_u64())
}

#[test]
fn same_seed_same_draws() {
    let mut a = Arena::new(10.0, 10.0, vec![], 42);
    let mut b = Arena::new(10.0, 10.0, vec![], 42);
    assert_eq!(draws(&mut a), draws(&mut b));
}

#[test]
fn other_seed_other_draws() {
    let mut a = Arena::new(10.0, 10.0, vec![], 42);
    let mut b = Arena::new(10.0, 10.0, vec![], 43);
    assert_ne!(draws(&mut a), draws(&mut b));
}

#[test]
fn known_draws_for_a_seed() {
    // Fixed values: fail if a dependency update or a platform changes the sequence.
    let mut arena = Arena::new(10.0, 10.0, vec![], 42);
    assert_eq!(
        draws(&mut arena),
        [
            12_578_764_544_318_200_737,
            17_529_487_244_874_322_312,
            7_886_285_670_807_131_020,
            11_572_758_976_476_374_866,
        ]
    );
}

#[test]
fn the_reach_of_the_walls_and_the_twin_door_follow_both_sides_of_the_floor() {
    let mut arena = Arena::new(20.0, 12.0, Vec::new(), 0);
    assert_eq!(
        arena.reachable(),
        (Vec2::new(0.5, 0.5), Vec2::new(19.5, 11.5))
    );
    arena.door = Some(Vec2::new(0.0, 5.0));
    assert_eq!(
        arena.doors(),
        vec![Vec2::new(0.0, 5.0), Vec2::new(20.0, 7.0)]
    );
}

#[test]
fn a_fighter_down_or_on_the_run_decides_nothing() {
    // The hit of tick 0 stuns it; the next decision is at tick 6.
    let mut arena = stunning_duel(100);
    play(&mut arena, &[HIT, HIT_BACK], TICKS_PER_DECISION + 1);
    assert!(!arena.fighters[1].is_standing());
    assert_eq!(arena.fighters[1].action, Action::Wait);
    let mut arena = duel(2.0);
    arena.fighters[1].fleeing = true;
    play(&mut arena, &[Action::Wait, HIT_BACK], 1);
    assert_eq!(arena.fighters[1].action, Action::Wait);
}

#[test]
fn a_run_stops_once_the_fight_is_over_or_the_time_is_up() {
    let mut ais: Vec<Box<dyn CombatAi>> =
        vec![Box::new(Fixed(Action::Wait)), Box::new(Fixed(Action::Wait))];
    let mut arena = duel(0.5);
    arena.fighters[1].surrendered = true;
    run(&mut arena, &mut ais, 10);
    assert_eq!(arena.tick, 0);
    let mut arena = duel(0.5);
    run(&mut arena, &mut ais, 10);
    assert_eq!(arena.tick, 10);
}

#[test]
fn a_fighter_down_gets_up_or_not_only_at_its_last_tick() {
    let count = |arena: &Arena, wanted: EventKind| {
        let same = |e: &&Event| e.kind == wanted;
        arena.log.iter().filter(same).count()
    };
    let fighter = FighterId(1);
    for (percent, end) in [
        (100, EventKind::Rise { fighter }),
        (0, EventKind::KnockedOut { fighter }),
    ] {
        let mut arena = stunning_duel(percent);
        play(&mut arena, &[HIT, Action::Wait], 60);
        assert_eq!(count(&arena, end), 0);
        assert!(!arena.fighters[1].knocked_out);
        play(&mut arena, &[Action::Wait, Action::Wait], 1);
        assert_eq!(count(&arena, end), 1);
    }
}

#[test]
fn a_fighter_gets_up_when_the_draw_is_under_its_chance() {
    // Fighter 1 at its last tick down, getting up with `percent`.
    let down = |percent| {
        let mut arena = stunning_duel(percent);
        (arena.fighters[1].stuns, arena.fighters[1].stunned_ticks) = (1, 1);
        arena
    };
    let roll = down(0).rng.random_range(0..100);
    for (percent, rises) in [(roll, false), (roll + 1, true)] {
        let mut arena = down(percent);
        come_round(&mut arena);
        assert_eq!(arena.fighters[1].is_standing(), rises, "{percent} %");
    }
    // For sure: nothing is drawn.
    let mut arena = down(100);
    come_round(&mut arena);
    assert_eq!(arena.rng, down(100).rng);
}

#[test]
fn a_hit_stuns_when_the_draw_is_under_its_chance() {
    // A hit taking a tenth of the max HP: its chance is `hundredths`.
    let hit = |hundredths| {
        let mut arena = stunning_duel(100);
        arena.stun.blunt_hundredths = hundredths;
        let target = (FighterId(1), 1);
        strike(
            &mut arena,
            target,
            (10, false, false),
            (DamageKind::Blunt, 100),
            None,
        );
        arena
    };
    let roll = duel(0.5).rng.random_range(0..10_000);
    assert!(roll > 0);
    assert_eq!(hit(roll).fighters[1].stuns, 0);
    assert_eq!(hit(roll + 1).fighters[1].stuns, 1);
    // No chance to: nothing is drawn.
    assert_eq!(hit(0).rng, duel(0.5).rng);
}

#[test]
fn a_hit_that_takes_a_fighter_out_does_not_stun_it_too() {
    let stuns = |arena: &mut Arena| {
        arena.stun = StunRules {
            blunt_hundredths: 10_000,
            cutting_hundredths: 10_000,
            ..STUN
        };
        play(arena, &[HIT, Action::Wait], 1);
        assert!(!arena.fighters[1].is_fighting());
        arena.fighters[1].stuns
    };
    let mut dead = duel(0.5);
    dead.fighters[1].hp = HIT_DAMAGE;
    assert_eq!(stuns(&mut dead), 0);
    let mut given_up = duel(0.5);
    given_up.fighters[1].surrender_hp = 95;
    assert_eq!(stuns(&mut given_up), 0);
    assert_eq!(stuns(&mut cutting_duel(SURE, landing(0, 0, 1, 1))), 0);
}

#[test]
fn a_trap_is_said_to_let_go_only_once() {
    let mut arena = trapping();
    arena.fighters.pop();
    let wait = Action::Wait;
    play(&mut arena, &[LAY, wait], 31 + 90);
    let freed = |e: &&Event| matches!(e.kind, EventKind::Freed { .. });
    assert_eq!(arena.log.iter().filter(freed).count(), 1);
}

#[test]
fn a_wound_taking_no_hp_is_no_blow_and_a_lethal_one_draws_nothing() {
    let mut arena = duel(0.5);
    arena.tick = 5;
    assert_eq!(wound(&mut arena, 1, 0), (0, false));
    assert_eq!(arena.last_blow, 0);
    // On the run, where every fatal blow kills.
    arena.fighters[1].fleeing = true;
    assert_eq!(wound(&mut arena, 1, 200), (100, false));
    assert_eq!(arena.last_blow, 5);
    assert_eq!(arena.rng, duel(0.5).rng);
}

#[test]
fn a_fighter_at_its_threshold_gives_up_on_the_spot_or_runs_for_the_door() {
    let hit = |door| {
        let mut arena = duel(0.5);
        arena.door = door;
        arena.fighters[1].surrender_hp = 95;
        play(&mut arena, &[HIT, Action::Wait], 1);
        arena
    };
    let fighter = FighterId(1);
    let last = |arena: &Arena| arena.log.last().map(|e| e.kind);
    let arena = hit(None);
    assert_eq!(last(&arena), Some(EventKind::Surrender { fighter }));
    assert!(arena.fighters[1].surrendered && !arena.fighters[1].fleeing);
    let door = Some(Vec2::new(10.0, 0.0));
    let mut arena = hit(door);
    assert_eq!(last(&arena), Some(EventKind::Flee { fighter }));
    assert!(arena.fighters[1].fleeing && arena.fighters[1].is_fighting());
    // Already on the run, it does not give up again; a limb lost, it cannot run.
    assert_eq!(give_up(&mut arena, 1), None);
    let mut arena = duel(0.5);
    arena.door = door;
    let maimed = &mut arena.fighters[1];
    (maimed.surrendered, maimed.severed) = (true, Some(Location::Leg(Side::Left)));
    assert_eq!(
        give_up(&mut arena, 1),
        Some(EventKind::Surrender { fighter })
    );
}

#[test]
fn a_part_is_severed_when_the_draw_is_under_the_chance_and_no_chance_draws_nothing() {
    let target = fighter(1, 0.0, 0.0);
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let roll = rng.clone().random_range(0..10_000_u32);
    assert!(roll > 0);
    // 10 of its 100 HP: the chance is `limb_hundredths` itself.
    let arm = Location::Arm(Side::Left);
    let cut = |limb_hundredths| {
        let rules = CutRules {
            limb_hundredths,
            ..CUT
        };
        severs(&mut rng.clone(), (10, false), &target, arm, &rules)
    };
    assert!(!cut(roll));
    assert!(cut(roll + 1));
    let next = rng.clone().next_u64();
    let hit = (10, false);
    assert!(!severs(&mut rng, hit, &target, Location::Body, &SURE));
    assert_eq!(rng.next_u64(), next);
}

#[test]
fn the_distance_between_two_fighters_is_from_edge_to_edge() {
    let from_first = |x, y| edge_distance(&fighter(0, 5.0, 5.0), &fighter(1, x, y));
    // 3 m and 4 m aside: 5 m between the centers.
    assert!((from_first(8.0, 9.0) - (5.0 - 2.0 * RADIUS)).abs() < 1e-9);
    assert!(from_first(5.0, 5.5).abs() < 1e-9);
}

#[test]
fn a_shot_grazing_a_pillar_goes_through() {
    let pillars = [pillar(10.0, 10.0, 1.0)];
    let shot = |y| shot_blocked(&pillars, Vec2::new(3.0, y), Vec2::new(17.0, y));
    assert!(!shot(11.0));
    assert!(shot(10.99));
}

#[test]
fn the_distance_to_a_segment_without_length_is_to_its_point() {
    let point = Vec2::new(4.0, 5.0);
    let distance = segment_distance(Vec2::new(1.0, 1.0), point, point);
    assert!((distance - 5.0).abs() < 1e-9, "{distance}");
}

#[test]
fn gathering_is_of_use_on_a_floor_with_an_element_until_the_reserve_is_full() {
    let gathers = |element, current| {
        let mut arena = throwing_duel(element);
        arena.fighters[0].elements.current = current;
        of_use(&arena, &arena.fighters[0], 1, &arena.fighters[1])
    };
    assert!(gathers(Some(Element::Sand), 0));
    assert!(gathers(Some(Element::Sand), 3));
    assert!(!gathers(Some(Element::Sand), 4));
    assert!(!gathers(None, 0));
}

#[test]
fn a_spell_is_of_use_in_reach_with_a_clear_shot() {
    let useful =
        |arena: &Arena, spell| of_use(arena, &arena.fighters[0], spell, &arena.fighters[1]);
    assert!(useful(&duel(1.0), 0));
    assert!(!useful(&duel(1.5), 0));
    assert!(!useful(&duel(1.0), 1));
    let mut arena = duel(3.0);
    let spell = &mut arena.fighters[0].spells[0];
    (spell.range, spell.reach) = (Range::Ranged, 10.0);
    assert!(useful(&arena, 0));
    arena.pillars = vec![pillar(7.0, 5.0, 0.5)];
    assert!(!useful(&arena, 0));
}

#[test]
fn a_mine_is_of_use_with_its_target_out_of_its_blast_unless_it_is_a_trap() {
    // `MINES` blasts 1.5 m around: up to 0.5 m between the edges.
    let useful = |gap, mine, trap| {
        let mut arena = duel(gap);
        arena.mine_rules = MINES;
        let spell = &mut arena.fighters[0].spells[0];
        (spell.mine, spell.trap, spell.reach) = (mine, trap, 5.0);
        of_use(&arena, &arena.fighters[0], 0, &arena.fighters[1])
    };
    assert!(!useful(0.25, true, None));
    assert!(!useful(0.5, true, None));
    assert!(useful(1.0, true, None));
    assert!(useful(4.0, true, None));
    assert!(useful(0.25, true, Some(HOLD)));
    assert!(useful(0.25, false, None));
}

#[test]
fn a_shooter_strikes_between_its_spells_only_once_the_enemy_has_closed_in() {
    // A thrower with a weapon reaching 3 m as its auto attack, its throw reaching `reach`
    // and ready after `cooldown` ticks, `gap` meters from an enemy threatening up to 2 m.
    let strikes = |gap: f64, reach: f64, cooldown| {
        let fighters = vec![test_thrower(0, 5.0, 5.0), fighter(1, 6.0 + gap, 5.0)];
        let mut arena = Arena::new(20.0, 20.0, fighters, 0);
        let shooter = &mut arena.fighters[0];
        shooter.auto_attack = Some(0);
        shooter.elements.current = 2;
        shooter.spells[0].reach = reach.min(3.0);
        shooter.spells[2].reach = reach;
        shooter.cooldowns[2] = cooldown;
        assert!((longest_reach(shooter) - reach).abs() < 1e-9);
        can_cast_on(&arena, &arena.fighters[0], 0, &arena.fighters[1])
    };
    assert!(strikes(1.0, 8.0, 10));
    assert!(strikes(2.0, 8.0, 10));
    // Its throw is ready, or the enemy is still too far to threaten it.
    assert!(!strikes(1.0, 8.0, 0));
    assert!(!strikes(2.5, 8.0, 10));
    // It does not outrange the enemy: no shooter, it waits for its throw.
    assert!(!strikes(1.0, 2.0, 10));
}

#[test]
fn a_caught_shooter_does_not_strike_out_of_its_weapon_s_reach() {
    let mut arena = throwing_duel(None);
    arena.fighters[1].position.x = 7.5;
    let shooter = &mut arena.fighters[0];
    shooter.auto_attack = Some(0);
    shooter.elements.current = 2;
    shooter.cooldowns[2] = 10;
    // 1.5 m away, its weapon reaches 1 m.
    assert!(!can_cast_on(
        &arena,
        &arena.fighters[0],
        0,
        &arena.fighters[1]
    ));
}

/// The way from `from` past the edge of `around`, turned left of it (towards higher
/// angles) or right: as far as its center, 0.1 rad past the tangent.
fn past(around: Pillar, from: Vec2, left: bool) -> Vec2 {
    let (x, y) = (around.x - from.x, around.y - from.y);
    let distance = libm::hypot(x, y);
    let turn = libm::asin((around.radius + RADIUS) / distance) + 0.1;
    let angle = libm::atan2(y, x) + if left { turn } else { -turn };
    Vec2::new(distance * libm::cos(angle), distance * libm::sin(angle))
}

#[track_caller]
fn assert_way(way: Vec2, expected: Vec2) {
    let gap = libm::hypot(way.x - expected.x, way.y - expected.y);
    assert!(gap < 1e-6, "{way:?}, expected {expected:?}");
}

#[test]
fn the_way_around_a_pillar_passes_its_edge_on_the_side_of_the_target() {
    let from = Vec2::new(2.0, 3.0);
    let around = pillar(6.0, 6.0, 1.0);
    for (to, left) in [
        (Vec2::new(10.0, 9.5), true),
        (Vec2::new(10.0, 8.5), false),
        (Vec2::new(9.5, 9.0), true),
        (Vec2::new(10.5, 9.0), false),
    ] {
        assert_way(
            path_direction(&[around], from, to),
            past(around, from, left),
        );
    }
    // The other way across: to the left of it is now towards lower y.
    let (from, to) = (Vec2::new(10.0, 9.0), Vec2::new(2.0, 2.5));
    assert_way(
        path_direction(&[around], from, to),
        past(around, from, true),
    );
}

#[test]
fn a_pillar_as_good_as_right_ahead_is_passed_towards_higher_y() {
    let (from, to) = (Vec2::new(0.0, 0.0), Vec2::new(14.0, 0.0));
    let around = pillar(7.0, 5e-10, 1.0);
    assert_way(
        path_direction(&[around], from, to),
        past(around, from, true),
    );
}

#[test]
fn the_way_goes_around_the_nearest_pillar_first() {
    let (from, to) = (Vec2::new(0.0, 0.0), Vec2::new(14.0, 0.0));
    let (near, far) = (pillar(4.0, 0.5, 1.0), pillar(9.0, -0.5, 1.0));
    for pillars in [[near, far], [far, near]] {
        assert_way(path_direction(&pillars, from, to), past(near, from, false));
    }
    // As near as each other: the first of the arena's.
    let twin = pillar(4.0, -0.5, 1.0);
    assert_way(
        path_direction(&[near, twin], from, to),
        past(near, from, false),
    );
    assert_way(
        path_direction(&[twin, near], from, to),
        past(twin, from, true),
    );
}

#[test]
fn a_pillar_just_cleared_or_right_beside_the_fighter_is_not_in_the_way() {
    let (from, to) = (Vec2::new(0.0, 0.0), Vec2::new(14.0, 0.0));
    let cleared = pillar(7.0, 0.5 + RADIUS, 0.5);
    assert_eq!(path_direction(&[cleared], from, to), to);
    let beside = pillar(0.0, 0.9, 0.5);
    assert_eq!(path_direction(&[beside], from, to), to);
}

#[test]
fn a_lone_caster_that_cannot_miss_draws_nothing() {
    // Fighter 1, as fast, casts nothing: no tie to settle.
    let mut arena = duel(0.5);
    let next = arena.rng.clone().next_u64();
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100 - HIT_DAMAGE);
    assert_eq!(arena.rng.next_u64(), next);
}

#[test]
fn a_strike_aimed_at_oneself_does_nothing_even_where_one_can_gather() {
    let mut arena = throwing_duel(Some(Element::Stone));
    play(&mut arena, &[HIT_BACK, Action::Wait], 1);
    assert_eq!(arena.fighters[0].endurance.current, 50);
    assert_eq!(arena.log, Vec::new());
}

#[test]
fn mines_fall_aside_across_the_caster_s_line() {
    let lay = |at: Vec2, blast_radius| {
        let mut arena = mining(600);
        (
            arena.mine_rules.max_per_fighter,
            arena.mine_rules.blast_radius,
        ) = (3, blast_radius);
        arena.fighters[0].spells[0].blows = 3;
        arena.fighters[1].position = at;
        arena.fighters[0].action = LAY;
        cast_spells(&mut arena);
        arena.mines.iter().map(|m| m.position).collect::<Vec<_>>()
    };
    let check = |mines: &[Vec2], expected: &[Vec2]| {
        assert_eq!(mines.len(), expected.len());
        for (m, e) in mines.iter().zip(expected) {
            let gap = libm::hypot(m.x - e.x, m.y - e.y);
            assert!(gap < 1e-9, "{mines:?}, expected {expected:?}");
        }
    };
    // 3 m and 4 m aside from (5, 5): each next mine 1.8 m further along (-0.8, 0.6).
    check(
        &lay(Vec2::new(8.0, 9.0), 1.5),
        &[
            Vec2::new(8.0, 9.0),
            Vec2::new(6.56, 10.08),
            Vec2::new(5.12, 11.16),
        ],
    );
    // On the very spot of the caster, no line: along y, 1.2 m apart.
    check(
        &lay(Vec2::new(5.0, 5.0), 0.9),
        &[
            Vec2::new(5.0, 5.0),
            Vec2::new(5.0, 6.2),
            Vec2::new(5.0, 7.4),
        ],
    );
}

/// An armed mine of `owner`'s first spell at `x`, on the line of [`mining`]'s fighters.
fn armed(owner: u32, x: f64) -> Mine {
    Mine {
        position: Vec2::new(x, 5.0),
        owner: FighterId(owner),
        spell: 0,
        armed_at: 0,
        gone_at: 300,
    }
}

#[test]
fn a_mine_goes_off_once_a_fighter_s_edge_is_over_it() {
    // A mine 0.5 m wide around: touched from under 1 m.
    let goes_off = |gap: f64| {
        let mut arena = mining(600);
        arena.mine_rules.radius = 0.5;
        arena.mines = vec![armed(0, 10.0 - gap)];
        blast_mines(&mut arena);
        arena.mines.is_empty()
    };
    assert!(goes_off(0.75));
    assert!(!goes_off(1.0));
}

#[test]
fn a_mine_without_a_layer_goes_off_harmless() {
    let mut arena = mining(600);
    arena.mines = vec![armed(3, 10.0)];
    blast_mines(&mut arena);
    assert_eq!(arena.mines, Vec::new());
    assert!(arena.fighters.iter().all(|f| f.hp == 100));
    assert_eq!(arena.log, Vec::new());
}

#[test]
fn a_blast_reaches_its_radius_and_counts_for_its_layer_but_on_itself() {
    let mut arena = mining(600);
    arena.fighters[0].position.x = 9.0;
    arena.fighters[2].position.x = 11.5;
    arena.mines = vec![armed(0, 10.0)];
    blast_mines(&mut arena);
    let hp: Vec<u32> = arena.fighters.iter().map(|f| f.hp).collect();
    assert_eq!(hp, [90, 90, 90]);
    assert_eq!(arena.fighters[0].round_damage, 20);
}

#[test]
fn only_a_cutting_mine_severs() {
    let severed = |kind| {
        let mut arena = mining(600);
        arena.fighters[0].spells[0].damage_kind = kind;
        (arena.cut, arena.hits) = (SURE, Some(landing(0, 0, 1, 0)));
        arena.mines = vec![armed(0, 10.0)];
        blast_mines(&mut arena);
        assert_eq!(arena.fighters[1].hp, 90);
        arena.fighters[1].severed.is_some()
    };
    assert!(severed(DamageKind::Cutting));
    assert!(!severed(DamageKind::Blunt));
}

#[test]
fn a_trap_counts_for_its_layer_and_holds_only_who_still_fights() {
    // The trap at `x` goes off on a fighter 1 with `hp` left.
    let snap = |x, hp, ticks| {
        let mut arena = trapping();
        arena.fighters[0].spells[0].trap = Some(TrapData { ticks, ..HOLD });
        arena.fighters[1].hp = hp;
        arena.mines = vec![armed(0, x)];
        blast_mines(&mut arena);
        assert_eq!(arena.mines, Vec::new());
        arena
    };
    let arena = snap(10.0, 100, 45);
    assert_eq!(arena.fighters[0].round_damage, 10);
    assert!(arena.fighters[1].trapped().is_some());
    // Caught in its own.
    let arena = snap(5.0, 100, 45);
    assert_eq!(arena.fighters[0].hp, 90);
    assert_eq!(arena.fighters[0].round_damage, 0);
    // Killed by its bite, or a trap that does not hold.
    let arena = snap(10.0, 10, 45);
    assert!(!arena.fighters[1].is_alive());
    assert_eq!(arena.fighters[1].effects, Vec::new());
    let arena = snap(10.0, 100, 0);
    assert_eq!(arena.fighters[1].hp, 90);
    assert_eq!(arena.fighters[1].effects, Vec::new());
}

#[test]
fn a_spell_without_an_area_hits_its_target_alone() {
    let fighters = vec![
        fighter(0, 5.0, 5.0),
        fighter(1, 6.5, 5.0),
        fighter(2, 6.5, 5.0),
    ];
    let mut arena = Arena::new(20.0, 20.0, fighters, 0);
    arena.fighters[0].action = HIT;
    cast_spells(&mut arena);
    let hp: Vec<u32> = arena.fighters.iter().map(|f| f.hp).collect();
    assert_eq!(hp, [100, 100 - HIT_DAMAGE, 100]);
}

#[test]
fn a_spell_strikes_all_its_blows_while_its_target_still_fights() {
    let blows = |hp| {
        let mut arena = duel(0.5);
        arena.fighters[0].spells[0].blows = 3;
        arena.fighters[1].hp = hp;
        play(&mut arena, &[HIT, Action::Wait], 1);
        let cast = |e: &&Event| matches!(e.kind, EventKind::Cast { .. });
        let struck = arena.log.iter().filter(cast).count();
        (struck, arena.fighters[1].hp)
    };
    assert_eq!(blows(100), (3, 100 - 3 * HIT_DAMAGE));
    assert_eq!(blows(2 * HIT_DAMAGE), (2, 0));
}

#[test]
fn a_target_stunned_by_a_blow_is_spared_the_rest_of_the_cast() {
    // Three blows, each stunning for sure at `stun_percent` 100, never at 0.
    let struck = |stun_percent| {
        let mut arena = stunning_duel(100);
        let spell = &mut arena.fighters[0].spells[0];
        (spell.blows, spell.stun_percent) = (3, stun_percent);
        play(&mut arena, &[HIT, Action::Wait], 1);
        (arena.fighters[1].stuns, arena.fighters[1].hp)
    };
    assert_eq!(struck(100), (1, 100 - HIT_DAMAGE));
    assert_eq!(struck(0), (0, 100 - 3 * HIT_DAMAGE));
}

#[test]
fn a_mine_stuns_with_the_chance_of_its_spell() {
    let stuns = |stun_percent| {
        let mut arena = stunning_duel(100);
        let spell = &mut arena.fighters[0].spells[0];
        (spell.mine, spell.stun_percent) = (true, stun_percent);
        arena.mine_rules = MINES;
        play(&mut arena, &[HIT, Action::Wait], 200);
        assert!(
            arena
                .log
                .iter()
                .any(|e| matches!(e.kind, EventKind::Blast { .. }))
        );
        arena.fighters[1].stuns
    };
    assert_eq!((stuns(100) > 0, stuns(0)), (true, 0));
}

#[test]
fn a_miss_lands_nowhere() {
    let mut arena = duel(0.5);
    arena.fighters[0].spells[0].accuracy_percent = 0;
    arena.hits = Some(landing(0, 1, 0, 0));
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.log.len(), 1);
    assert!(matches!(
        arena.log[0].kind,
        EventKind::Cast {
            missed: true,
            part: None,
            ..
        }
    ));
}

#[test]
fn a_part_bleeds_when_the_draw_is_under_its_chance_drawn_only_above_zero() {
    let mut rng = bleeding_duel().rng;
    roll_location(&mut rng, &landing(0, 1, 0, 0));
    let landed = rng.clone();
    let roll = rng.random_range(0..100_u32);
    assert!(roll > 0);
    let hit = |bleed_percent| {
        let mut arena = bleeding_duel();
        arena.fighters[0].spells[0].bleed_percent = bleed_percent;
        play(&mut arena, &[HIT, Action::Wait], 1);
        arena
    };
    let bleeds = |percent| hit(percent).fighters[1].bleeds(Location::Body);
    assert!(!bleeds(roll));
    assert!(bleeds(roll + 1));
    assert_eq!(hit(0).rng.next_u64(), landed.clone().next_u64());
}

#[test]
fn an_effect_without_strength_or_time_leaves_nothing() {
    let drop = |percent, ticks| Some(AccuracyDrop { percent, ticks });
    let poison = |hp_percent_per_second, seconds| {
        Some(PoisonData {
            hp_percent_per_second,
            seconds,
        })
    };
    let hold = |ticks| Some(TrapData { ticks, ..HOLD });
    let left = |accuracy_drop, poison, hold| {
        let mut arena = duel(0.5);
        let spell = &mut arena.fighters[0].spells[0];
        (spell.accuracy_drop, spell.poison, spell.hold) = (accuracy_drop, poison, hold);
        arena.fighters[0].action = HIT;
        cast_spells(&mut arena);
        assert_eq!(arena.fighters[1].hp, 100 - HIT_DAMAGE);
        arena.fighters[1].effects.len()
    };
    assert_eq!(left(drop(20, 60), poison(1, 2), hold(45)), 3);
    assert_eq!(left(drop(0, 60), poison(0, 2), hold(0)), 0);
    assert_eq!(left(drop(20, 0), poison(1, 0), None), 0);
}

#[test]
fn a_new_poison_takes_the_place_of_the_old_one_alone() {
    let mut arena = duel(0.5);
    let spell = &mut arena.fighters[0].spells[0];
    spell.poison = Some(PoisonData {
        seconds: 10,
        ..POISON
    });
    spell.accuracy_drop = Some(AccuracyDrop {
        percent: 20,
        ticks: 600,
    });
    play(&mut arena, &[HIT, Action::Wait], 31);
    let count = |poisoned| {
        let effects = &arena.fighters[1].effects;
        effects
            .iter()
            .filter(|l| matches!(l.effect, Effect::Poisoned { .. }) == poisoned)
            .count()
    };
    assert_eq!((count(true), count(false)), (1, 2));
}

/// A duel 3 m apart where fighter 0's spell is a net: it holds for 60 ticks, taking 25 %
/// more damage, and hurts nobody.
fn netting() -> Arena {
    let mut arena = duel(3.0);
    let spell = &mut arena.fighters[0].spells[0];
    (spell.range, spell.reach, spell.power) = (Range::Ranged, 5.0, 0);
    spell.hold = Some(crate::design_data::TrapData {
        ticks: 60,
        damage_percent: 25,
    });
    arena
}

#[test]
fn a_net_holds_its_target_unhurt_and_is_not_thrown_on_one_already_held() {
    let mut arena = netting();
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100);
    assert_eq!(arena.fighters[1].trapped(), Some(25));
    assert_eq!(arena.last_blow, 0);
    let text = crate::log::log_text(&arena);
    assert!(
        text.contains("fighter 0 casts Coup on fighter 1: caught"),
        "{text}"
    );
    // Ready again while it still holds: the net is kept.
    arena.fighters[0].cooldowns[0] = 0;
    let endurance = arena.fighters[0].endurance.current;
    play(&mut arena, &[HIT, Action::Wait], 6);
    assert_eq!(arena.fighters[0].endurance.current, endurance);
    // Free, it is caught again.
    arena.fighters[1].effects.clear();
    play(&mut arena, &[HIT, Action::Wait], 6);
    assert_eq!(arena.fighters[1].trapped(), Some(25));
}

#[test]
fn a_net_is_no_threat_by_itself() {
    let arena = netting();
    assert!(longest_reach(&arena.fighters[0]).abs() < f64::EPSILON);
    let mut hurting = netting();
    hurting.fighters[0].spells[0].power = 1;
    assert!((longest_reach(&hurting.fighters[0]) - 5.0).abs() < f64::EPSILON);
}

#[test]
fn a_blow_stronger_on_a_held_target_adds_up_with_what_holds_it() {
    let damage = |held: Option<u32>| {
        let mut arena = duel(0.5);
        arena.fighters[0].spells[0].held_damage_percent = 100;
        arena.fighters[1]
            .effects
            .extend(held.map(|damage_percent| Lasting {
                effect: Effect::Trapped { damage_percent },
                ticks_left: 90,
            }));
        play(&mut arena, &[HIT, Action::Wait], 1);
        100 - arena.fighters[1].hp
    };
    assert_eq!(damage(None), HIT_DAMAGE);
    assert_eq!(damage(Some(0)), 2 * HIT_DAMAGE);
    assert_eq!(damage(Some(50)), HIT_DAMAGE * 5 / 2);
}

/// Fighter 0 at (5, 5) with one spell pulling 8 m away, fighter 1 at (11, 5) held for 90
/// ticks.
fn pulling() -> Arena {
    let mut arena = Arena::new(
        20.0,
        20.0,
        vec![fighter(0, 5.0, 5.0), fighter(1, 11.0, 5.0)],
        0,
    );
    let spell = &mut arena.fighters[0].spells[0];
    (spell.pulls, spell.range, spell.reach, spell.power) = (true, Range::Ranged, 8.0, 0);
    arena.fighters[1].effects.push(Lasting {
        effect: Effect::Trapped { damage_percent: 0 },
        ticks_left: 90,
    });
    arena
}

/// Where fighter 1 stands once fighter 0 of `arena` cast its pull.
fn pulled_x(mut arena: Arena) -> f64 {
    arena.fighters[0].action = HIT;
    cast_spells(&mut arena);
    let at = arena.fighters[1].position;
    assert!((at.y - 5.0).abs() < 1e-9, "off the line: {at:?}");
    at.x
}

#[test]
fn a_held_target_is_pulled_into_contact_unhurt_and_still_held() {
    let mut arena = pulling();
    let next = arena.rng.clone().next_u64();
    play(&mut arena, &[HIT, Action::Wait], 1);
    let target = &arena.fighters[1];
    assert!((target.position.x - 6.0).abs() < 1e-9, "{target:?}");
    assert_eq!(target.hp, 100);
    assert!(target.trapped().is_some());
    assert_eq!(arena.fighters[0].endurance.current, 40);
    assert_eq!(arena.fighters[0].cooldowns[0], 30);
    assert_eq!(arena.fighters[0].action, Action::Wait);
    assert_eq!(arena.rng.next_u64(), next, "nothing drawn");
    let text = crate::log::log_text(&arena);
    assert!(
        text.contains("fighter 0 casts Coup: fighter 1 is pulled in"),
        "{text}"
    );
    assert_eq!(crate::log::Report::new(&arena).fighters[0].spells_cast, 1);
}

#[test]
fn only_a_held_target_in_reach_that_can_come_closer_is_pulled() {
    let casts = |change: &dyn Fn(&mut Arena)| {
        let mut arena = pulling();
        change(&mut arena);
        let useful = of_use(&arena, &arena.fighters[0], 0, &arena.fighters[1]);
        arena.fighters[0].action = HIT;
        cast_spells(&mut arena);
        assert_eq!(arena.log.len(), usize::from(useful));
        assert_eq!(arena.fighters[0].cooldowns[0] > 0, useful);
        useful
    };
    assert!(casts(&|_| {}));
    assert!(!casts(&|a| a.fighters[1].effects.clear()));
    assert!(!casts(&|a| a.fighters[1].position.x = 14.5));
    // Half a meter closer at least.
    assert!(casts(&|a| a.fighters[1].position.x = 6.5));
    assert!(!casts(&|a| a.fighters[1].position.x = 6.4));
    // Melee or not, a pillar right in front of the target holds it back.
    assert!(!casts(&|a| a.pillars = vec![pillar(9.5, 5.0, 1.0)]));
    assert!(!casts(&|a| {
        a.fighters[0].spells[0].range = Range::Melee;
        a.pillars = vec![pillar(9.5, 5.0, 1.0)];
    }));
}

#[test]
fn a_pulled_target_stops_against_a_pillar_or_a_fighter_in_the_way() {
    // Its edge clears the line of the shot, not the body of the target.
    let mut arena = pulling();
    arena.pillars = vec![pillar(8.0, 5.8, 0.5)];
    // 1 m between centers, 0.8 m aside: 0.6 m before.
    assert!((pulled_x(arena.clone()) - 8.6).abs() < 1e-9);
    arena.pillars = vec![pillar(8.0, 6.0, 0.5)];
    assert!((pulled_x(arena) - 6.0).abs() < 1e-9, "just clear of it");
    let mut arena = pulling();
    arena.pillars = vec![pillar(12.5, 5.0, 0.5)];
    assert!((pulled_x(arena) - 6.0).abs() < 1e-9, "behind it");
    let mut arena = pulling();
    arena.fighters.push(fighter(2, 8.0, 5.0));
    assert!((pulled_x(arena.clone()) - 9.0).abs() < 1e-9);
    arena.fighters[2].hp = 0;
    assert!((pulled_x(arena) - 6.0).abs() < 1e-9, "over a dead one");
}

#[test]
fn a_target_pulled_over_an_armed_mine_or_trap_stops_there_and_sets_it_off() {
    let crossing = |armed_at, trap| {
        let mut arena = pulling();
        arena.mine_rules = MINES;
        let mut layer = fighter(2, 18.0, 18.0);
        (layer.spells[0].mine, layer.spells[0].trap) = (true, trap);
        arena.fighters.push(layer);
        arena.mines = vec![Mine {
            armed_at,
            ..armed(2, 8.0)
        }];
        play(&mut arena, &[HIT, Action::Wait, Action::Wait], 2);
        arena
    };
    let arena = crossing(0, None);
    assert!((arena.fighters[1].position.x - 8.0).abs() < 1e-9);
    assert_eq!(arena.mines, Vec::new());
    assert_eq!(arena.fighters[1].hp, 90);
    assert_eq!(arena.fighters[1].trapped(), None, "the blast frees it");
    // A trap holds it in place of what did.
    let trap = TrapData {
        ticks: 45,
        damage_percent: 30,
    };
    let arena = crossing(0, Some(trap));
    let held: Vec<_> = arena.fighters[1].effects.iter().map(|l| l.effect).collect();
    assert_eq!(held, [Effect::Trapped { damage_percent: 30 }]);
    // Not armed yet, it is passed over.
    let arena = crossing(60, None);
    assert!((arena.fighters[1].position.x - 6.0).abs() < 1e-9);
    assert_eq!(arena.mines.len(), 1);
}

#[test]
fn a_pull_is_no_threat() {
    let mut f = pulling().fighters[0].clone();
    assert!(longest_reach(&f) < 1e-9);
    f.spells.push(fighter(0, 0.0, 0.0).spells[0].clone());
    assert!((longest_reach(&f) - 1.0).abs() < 1e-9);
}

/// Fighter 0 at (5, 5) with one spell rushing up to 8 m to strike within 1 m, fighter 1 at
/// (11, 5).
fn rushing() -> Arena {
    let mut arena = duel(5.0);
    let spell = &mut arena.fighters[0].spells[0];
    (spell.rushes, spell.reach) = (Some(1.0), 8.0);
    arena
}

/// Where fighter 0 of `arena` ends its rush, and whether it struck fighter 1.
fn rushed(mut arena: Arena) -> (f64, bool) {
    arena.fighters[0].action = HIT;
    cast_spells(&mut arena);
    let (caster, target) = (&arena.fighters[0], &arena.fighters[1]);
    assert_eq!(caster.endurance.current, 40, "spent, stopped or not");
    assert_eq!(caster.cooldowns[0], 30);
    assert_eq!(caster.action, Action::Wait);
    assert!((target.position.x - 11.0).abs() < 1e-9, "{target:?}");
    let at = caster.position;
    assert!((at.y - 5.0).abs() < 1e-9, "off the line: {at:?}");
    let report = crate::log::Report::new(&arena);
    assert_eq!(report.fighters[0].spells_cast, 1);
    let struck = target.hp < 100;
    let stopped = matches!(arena.log[0].kind, EventKind::Rush { stopped: true, .. });
    assert_eq!(struck, !stopped);
    (at.x, struck)
}

/// `rushed` ends at `x`, striking or not.
fn assert_rush(arena: &Arena, x: f64, strikes: bool) {
    let (at, struck) = rushed(arena.clone());
    assert!((at - x).abs() < 1e-9, "at {at}, not {x}");
    assert_eq!(struck, strikes);
}

#[test]
fn a_rush_carries_its_caster_into_contact_and_strikes() {
    let mut arena = rushing();
    assert_rush(&arena, 10.0, true);
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert_eq!(arena.fighters[1].hp, 100 - HIT_DAMAGE);
    let text = crate::log::log_text(&arena);
    assert!(
        text.contains("fighter 0 casts Coup: rushes at fighter 1\n"),
        "{text}"
    );
    // Missed, it still is there.
    let mut arena = rushing();
    arena.fighters[0].spells[0].accuracy_percent = 0;
    play(&mut arena, &[HIT, Action::Wait], 1);
    assert!((arena.fighters[0].position.x - 10.0).abs() < 1e-9);
    assert_eq!(arena.fighters[1].hp, 100);
}

#[test]
fn a_rush_is_cast_neither_in_contact_nor_out_of_reach_nor_by_a_fighter_held() {
    let casts = |change: &dyn Fn(&mut Arena)| {
        let mut arena = rushing();
        change(&mut arena);
        arena.fighters[0].action = HIT;
        cast_spells(&mut arena);
        assert_eq!(arena.log.is_empty(), arena.fighters[0].cooldowns[0] == 0);
        !arena.log.is_empty()
    };
    assert!(casts(&|_| {}));
    assert!(casts(&|a| a.fighters[1].position.x = 7.1));
    assert!(!casts(&|a| a.fighters[1].position.x = 7.0));
    assert!(!casts(&|a| a.fighters[1].position.x = 6.0));
    assert!(!casts(&|a| a.fighters[1].position.x = 14.1));
    for effect in [Effect::Trapped { damage_percent: 0 }, Effect::Paralysed] {
        assert!(!casts(&|a| a.fighters[0].effects.push(Lasting {
            effect,
            ticks_left: 30,
        })));
    }
}

#[test]
fn a_rush_is_stopped_by_a_pillar_or_a_fighter_in_the_way() {
    let mut arena = rushing();
    arena.pillars = vec![pillar(8.0, 5.8, 0.5)];
    // 1 m between centers, 0.8 m aside: 0.6 m before.
    assert_rush(&arena, 7.4, false);
    let text = {
        arena.fighters[0].action = HIT;
        cast_spells(&mut arena);
        crate::log::log_text(&arena)
    };
    assert!(text.contains("rushes at fighter 1, stopped on the way"));
    arena = rushing();
    arena.fighters.push(fighter(2, 8.0, 5.0));
    assert_rush(&arena, 7.0, false);
    // Stopped, but close enough to strike.
    arena.fighters[2].position = Vec2::new(10.1, 5.8);
    assert_rush(&arena, 9.5, true);
    arena.fighters[2].position = Vec2::new(8.0, 5.0);
    arena.fighters[2].hp = 0;
    assert_rush(&arena, 10.0, true);
}

#[test]
fn a_rush_over_an_armed_mine_or_trap_stops_there_and_sets_it_off() {
    let crossing = |x, armed_at, trap| {
        let mut arena = rushing();
        arena.mine_rules = MINES;
        let mut layer = fighter(2, 18.0, 18.0);
        (layer.spells[0].mine, layer.spells[0].trap) = (true, trap);
        arena.fighters.push(layer);
        arena.mines = vec![Mine {
            armed_at,
            ..armed(2, x)
        }];
        play(&mut arena, &[HIT, Action::Wait, Action::Wait], 2);
        arena
    };
    let arena = crossing(8.0, 0, None);
    assert!((arena.fighters[0].position.x - 8.0).abs() < 1e-9);
    assert_eq!(arena.mines, Vec::new());
    assert_eq!((arena.fighters[0].hp, arena.fighters[1].hp), (90, 100));
    let trap = TrapData {
        ticks: 45,
        damage_percent: 30,
    };
    let arena = crossing(8.0, 0, Some(trap));
    assert_eq!(arena.fighters[0].trapped(), Some(30));
    assert_eq!(arena.fighters[1].hp, 100);
    // In contact already, it strikes before the trap snaps.
    let arena = crossing(9.5, 0, Some(trap));
    assert_eq!(arena.fighters[0].trapped(), Some(30));
    assert_eq!(arena.fighters[1].hp, 90);
    // Not armed yet, it is passed over.
    let arena = crossing(8.0, 60, None);
    assert!((arena.fighters[0].position.x - 10.0).abs() < 1e-9);
    assert_eq!(arena.mines.len(), 1);
}

#[test]
fn a_rush_threatens_from_where_it_strikes() {
    assert!((longest_reach(&rushing().fighters[0]) - 1.0).abs() < 1e-9);
}

#[test]
fn a_fight_with_rushes_replays_the_same() {
    let fight = || {
        let mut arena = rushing();
        arena.rng = ChaCha8Rng::seed_from_u64(5);
        for f in &mut arena.fighters {
            let mut rush = rushing().fighters[0].spells[0].clone();
            rush.accuracy_percent = 60;
            f.spells = vec![fighter(0, 0.0, 0.0).spells[0].clone(), rush];
            f.cooldowns = vec![0, 0];
        }
        let mut ais: Vec<Box<dyn CombatAi>> = vec![Box::new(UtilityAi), Box::new(UtilityAi)];
        run(&mut arena, &mut ais, 5_000);
        arena
    };
    let arena = fight();
    let rushes = |e: &Event| matches!(e.kind, EventKind::Rush { .. });
    assert!(arena.log.iter().any(rushes));
    assert_eq!(arena.log, fight().log);
}
