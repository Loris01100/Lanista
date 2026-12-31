use std::rc::Rc;

use lanista_core::combat::{Arena, TICKS_PER_DECISION, TICKS_PER_SECOND};
use lanista_core::design_data::{Cost, DesignData};
use lanista_core::duel::{play, random_duel};
use lanista_core::fighter::equipment::Refused;
use lanista_core::fighter::injury::{Location, Side};
use lanista_core::fighter::{Effect, FighterId};
use lanista_core::log::{EventKind, Report, log_text};
use reesch::Bindings;

use super::panels::{clock, part_damage, states};
use super::*;
use crate::fatal_blow::FatalBlow;
use crate::fight_view::{Cast, Pose, Tone, Verdict};

/// Seed 15 has stuns and a knock-out.
const SEEDS: [u64; 5] = [42, 0, 1, 7, 15];

/// A career duel against an opponent, as the club screen names them.
fn named() -> Cast {
    Cast {
        names: vec!["votre combattant".into(), "l'adversaire".into()],
        club: vec![FighterId(0)],
        ..Cast::default()
    }
}

/// A career fight, watched frame by frame, is the very fight the career played.
#[test]
fn a_watched_career_fight_is_the_one_the_career_played() {
    use lanista_core::colosseum::ColosseumId;
    use lanista_core::fighter::career::{Activity, CareerFighter, WeekPlan};
    use lanista_core::staff::StaffEffects;
    use rand_chacha::ChaCha8Rng;
    use rand_chacha::rand_core::SeedableRng;

    let data = DesignData::load().unwrap();
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    let mut fighter = CareerFighter::random(&mut rng, &data);
    let plan = WeekPlan {
        activity: Activity::Fight(ColosseumId(0)),
        care: false,
        refused: Refused::NONE,
        loadout: 0,
        focus: None,
    };
    let fight = fighter
        .play_week(plan, None, StaffEffects::default(), &mut rng, &data)
        .unwrap()
        .fight
        .unwrap();
    let mut expected = fight.start(&data);
    let watched = Watched {
        arena: expected.clone(),
        cast: named(),
    };
    let mut screen = CombatScreen::watch(Rc::new(data), vec![watched], Bindings::new(Vec::new()));
    // Past the one-minute limit.
    for _ in 0..60 * 70 {
        screen.advance(1.0 / 60.0);
    }
    play(&mut expected);
    assert_eq!(log_text(&screen.fight().arena), log_text(&expected));
    assert_eq!(screen.fight().arena.tick, fight.ticks);
    assert!(screen.fight().result()[0].ends_with("remporte le combat."));
    assert!(!screen.running());
}

/// Three fights at once go each at its own pace, all as simulated, and stop on
/// their own; a click focus aside, they all play on.
#[test]
fn three_fights_watched_together_are_the_simulated_ones() {
    let data = Rc::new(DesignData::load().unwrap());
    let fights: Vec<Watched> = [42, 0, 15]
        .map(|seed| Watched {
            arena: random_duel(&data, seed),
            cast: Cast::default(),
        })
        .into();
    let mut screen = CombatScreen::watch(Rc::clone(&data), fights, Bindings::new(Vec::new()));
    assert_eq!(screen.thumbnailed(), [1, 2]);
    screen.focus = 2;
    assert_eq!(screen.thumbnailed(), [0, 1]);
    while screen.running() {
        screen.advance(1.0 / 60.0);
    }
    for (view, seed) in screen.views.iter().zip([42, 0, 15]) {
        assert_eq!(
            log_text(&view.arena),
            log_text(&simulated(seed)),
            "seed {seed}"
        );
    }
    // The big view leaves room for the sheets on each side, the scoreboard above, the
    // feed and the controls below.
    let main = screen.main_view(vec2(1280.0, 800.0));
    let world = screen.fight().world();
    let scale = 1280.0 / main.w;
    let side = world.x - main.x;
    assert!(
        side * scale >= SHEET_WIDTH + 2.0 * MARGIN - 1e-3,
        "{main:?}"
    );
    assert!((main.right() - world.right() - side).abs() < 1e-3);
    assert!((world.y - main.y) * scale >= TOP_ROOM - 1e-3);
    assert!((main.bottom() - world.bottom()) * scale >= BOTTOM_ROOM - 1e-3);
}

#[test]
fn spell_costs_and_cooldowns_read_in_french() {
    assert_eq!(tenths(45), "1,5");
    assert_eq!(tenths(1), "0,1");
    assert_eq!(tenths(30), "1,0");
    let cost = Cost {
        mana: 12,
        endurance: 0,
        elements: 1,
    };
    assert_eq!(cost_text(&cost), "12 mana 1 élém.");
    assert_eq!(cost_text(&Cost::default()), "");
}

#[test]
fn the_timer_counts_down_minutes_and_seconds() {
    assert_eq!(clock(lanista_core::duel::MAX_TICKS), "1:00");
    assert_eq!(clock(TICKS_PER_SECOND * 59 + 1), "1:00");
    assert_eq!(clock(TICKS_PER_SECOND * 5), "0:05");
    assert_eq!(clock(1), "0:01");
    assert_eq!(clock(0), "0:00");
}

#[test]
fn thumbnails_stack_in_the_bottom_left_corner() {
    let rects = thumbnail_rects(2, 1.5, 1200.0);
    assert_eq!(rects.len(), 2);
    assert!((rects[0].w - 1.5 * SHEET_WIDTH).abs() < 1e-3);
    assert!((rects[0].h * 16.0 / 10.0 - rects[0].w).abs() < 1e-3);
    assert!(rects[1].y > rects[0].bottom());
    assert!((rects[1].bottom() - (1200.0 - 1.5 * MARGIN)).abs() < 1e-3);
    assert!(rects.iter().all(|r| (r.x - 1.5 * MARGIN).abs() < 1e-6));
}

/// The loser of seed 402 dies: its stain starts at the death and keeps
/// spreading after the fight, the winner never bleeds.
#[test]
fn only_the_dead_bleed_from_their_death_on() {
    let mut screen = screen(402);
    // The fight lasts 115 ticks, about 4 s.
    for _ in 0..60 * 6 {
        if screen
            .fight()
            .looks
            .iter()
            .any(|look| look.dead_for.is_some())
        {
            break;
        }
        screen.advance(1.0 / 60.0);
    }
    let dead = screen
        .fight()
        .arena
        .fighters
        .iter()
        .position(|f| !f.is_alive())
        .unwrap();
    assert_eq!(screen.fight().looks[dead].dead_for, Some(0.0));
    for _ in 0..60 {
        screen.advance(1.0 / 60.0);
    }
    assert!((screen.fight().looks[dead].dead_for.unwrap() - 1.0).abs() < 1e-3);
    assert!(screen.fight().looks[1 - dead].dead_for.is_none());
}

/// In the standard duel of seed 1087, fighter 0 is knocked out: it lies down, alive,
/// without blood.
#[test]
fn a_fighter_knocked_out_lies_down_without_bleeding() {
    let mut screen = screen(1087);
    while screen.running() {
        screen.advance(1.0 / 60.0);
    }
    assert_eq!(screen.fight().looks[0].pose, Pose::Down);
    assert!(
        screen
            .fight()
            .looks
            .iter()
            .all(|look| look.dead_for.is_none())
    );
    assert_eq!(
        screen.fight().result(),
        [
            "combattant 1 remporte le combat.",
            "combattant 0 est mis K.-O."
        ]
    );
}

/// The loser of seed 5 falls at 0 HP: watched as a survivor of the fatal blow, it
/// lies down alive, without a cry, a stain or a darker body.
#[test]
fn a_survivor_of_the_fatal_blow_falls_and_lies_down_alive() {
    let mut fallen = simulated(5);
    let dead = fallen.fighters.iter().position(|f| !f.is_alive()).unwrap();
    let id = fallen.fighters[dead].id;
    fallen = random_duel(&DesignData::load().unwrap(), 5);
    let watched = Watched {
        arena: fallen,
        cast: Cast {
            survivors: vec![id],
            ..named()
        },
    };
    let mut screen = CombatScreen::watch(
        Rc::new(DesignData::load().unwrap()),
        vec![watched],
        Bindings::new(Vec::new()),
    );
    let mut sounds = Vec::new();
    while screen.running() {
        sounds.extend(screen.advance(1.0 / 60.0));
    }
    for _ in 0..60 {
        sounds.extend(screen.advance(1.0 / 60.0));
    }
    let view = screen.fight();
    assert!(!view.arena.fighters[dead].is_alive());
    assert_eq!(view.looks[dead].pose, Pose::Down);
    assert!(view.looks.iter().all(|look| look.dead_for.is_none()));
    assert!(!sounds.contains(&DEATH_SOUND));
    let name = view.name(id);
    let fell = format!("{name} tombe, laissé pour mort, mais survit.");
    assert!(view.result().contains(&fell), "{:?}", view.result());
}

/// In the standard duel of seed 459, fighter 1 loses an arm: it lies down, alive.
#[test]
fn a_fighter_that_lost_a_limb_lies_down_alive() {
    let mut screen = screen(459);
    while screen.running() {
        screen.advance(1.0 / 60.0);
    }
    assert_eq!(screen.fight().looks[1].pose, Pose::Down);
    assert!(
        screen
            .fight()
            .looks
            .iter()
            .all(|look| look.dead_for.is_none())
    );
    assert_eq!(
        screen.fight().result(),
        [
            "combattant 0 remporte le combat.",
            "combattant 1 a un membre tranché."
        ]
    );
}

/// In the standard duel of seed 1087, fighter 1 knocks fighter 0 out: a defeat for the
/// club of fighter 0, its opponent told as such; a victory for the club of fighter 1.
#[test]
fn the_result_tells_the_club_whether_it_won() {
    let data = Rc::new(DesignData::load().unwrap());
    let watch = |club: u32| {
        let duel = Watched {
            arena: random_duel(&data, 1087),
            cast: Cast {
                names: vec!["Datis".into(), "Chasseur".into()],
                club: vec![FighterId(club)],
                ..Cast::default()
            },
        };
        let mut screen =
            CombatScreen::watch(Rc::clone(&data), vec![duel], Bindings::new(Vec::new()));
        while screen.running() {
            screen.advance(1.0 / 60.0);
        }
        (screen.fight().verdict(), screen.fight().result())
    };
    assert_eq!(
        watch(0),
        (
            Some(Verdict::Defeat),
            vec![
                "Chasseur, l'adversaire, remporte le combat.".to_owned(),
                "Datis est mis K.-O.".to_owned()
            ]
        )
    );
    assert_eq!(watch(1).0, Some(Verdict::Victory));
    assert_eq!(watch(1).1[0], "Chasseur remporte le combat.");
}

#[test]
fn the_fighters_walk_in_and_are_shown_in_turn_before_the_fight() {
    let data = Rc::new(DesignData::load().unwrap());
    let duel = Watched {
        arena: random_duel(&data, 42),
        cast: Cast {
            intros: vec![crate::fight_view::Intro::default(); 2],
            ..named()
        },
    };
    let mut screen = CombatScreen::watch(data, vec![duel], Bindings::new(Vec::new()));
    let place = screen.fight().place(FighterId(0)).unwrap();
    screen.enter(0.0);
    // Still at the door.
    assert_eq!(screen.fight().fighter_at(place), None);
    let mut cards = Vec::new();
    let mut seconds = 0.0;
    while let Some(entrance) = &screen.entrance {
        if let Some(id) = entrance.card()
            && cards.last() != Some(&id)
        {
            cards.push(id);
        }
        screen.enter(0.1);
        seconds += 0.1;
    }
    assert_eq!(cards, [FighterId(0), FighterId(1)]);
    assert!((9.0..9.3).contains(&seconds), "{seconds} s");
    assert_eq!(screen.fight().fighter_at(place), Some(FighterId(0)));
    assert_eq!(screen.fight().arena.tick, 0);
}

/// Seed 402 ends in a death at tick 115: the blow is shown slowed down, then played
/// again close on the killer, then mirrored, and the fight stays the simulated one.
#[test]
fn the_fatal_blow_is_slowed_down_then_played_again_twice() {
    let mut screen = screen(402);
    let mut shots = Vec::new();
    let mut seconds = 0.0;
    while screen.running() || screen.fatal_blow.is_some() {
        screen.play(1.0 / 60.0);
        seconds += 1.0 / 60.0;
        let shot = screen
            .fatal_blow
            .as_ref()
            .filter(|blow| blow.playing())
            .map(|blow| (blow.replay().is_some(), blow.mirrored()));
        if let Some(shot) = shot
            && shots.last() != Some(&shot)
        {
            shots.push(shot);
        }
    }
    assert_eq!(shots, [(false, false), (true, false), (true, true)]);
    // The walk in, 2.3 s, the fight, 3.6 s, then the live shot and two replays
    // of 3.5 s each.
    assert!((14.0..19.0).contains(&seconds), "{seconds} s");
    assert_same_fight(&screen, 402);
}

#[test]
fn a_melee_has_no_fatal_blow() {
    let data = DesignData::load().unwrap();
    let mut melee = random_duel(&data, 402);
    let third = melee.fighters[0].clone();
    melee.fighters.push(third);
    assert!(FatalBlow::find(&melee).is_none());
    assert!(FatalBlow::find(&random_duel(&data, 402)).is_some());
}

/// The standard duel of `seed`, watched.
fn screen(seed: u64) -> CombatScreen {
    let data = Rc::new(DesignData::load().unwrap());
    let duel = Watched {
        arena: random_duel(&data, seed),
        cast: Cast::default(),
    };
    CombatScreen::watch(data, vec![duel], Bindings::new(Vec::new()))
}

/// What `simulate --seed <seed>` plays and prints.
fn simulated(seed: u64) -> Arena {
    let mut arena = random_duel(&DesignData::load().unwrap(), seed);
    play(&mut arena);
    arena
}

fn assert_same_fight(screen: &CombatScreen, seed: u64) {
    let expected = simulated(seed);
    let arena = &screen.fight().arena;
    assert_eq!(log_text(arena), log_text(&expected), "seed {seed}");
    assert_eq!(Report::new(arena), Report::new(&expected), "seed {seed}");
}

/// Phase 2 milestone: frame rate and speed change how the fight is shown,
/// never how it goes.
#[test]
fn watched_fight_is_the_simulated_one() {
    let frame_times = [1.0 / 60.0, 1.0 / 144.0, 0.05, 0.3];
    for seed in SEEDS {
        let mut screen = screen(seed);
        let mut frame = 0;
        while screen.running() {
            let speed = SPEEDS[frame % SPEEDS.len()];
            screen.advance(frame_times[frame % frame_times.len()] * speed);
            frame += 1;
        }
        assert_same_fight(&screen, seed);
    }
}

/// One cry per death, one hit per cast that hit whose impact frame is shown:
/// all the winner's hits, maybe not the loser's last one.
#[test]
fn sounds_follow_hits_and_deaths() {
    let mut screen = screen(42);
    let mut sounds = Vec::new();
    // 20 s, well past the end (133 ticks), so the last animations finish.
    for _ in 0..60 * 20 {
        sounds.extend(screen.advance(1.0 / 60.0));
    }
    let count = |sound| sounds.iter().filter(|&&s| s == sound).count();
    let arena = &screen.fight().arena;
    let casts = |winner_only: bool| {
        arena
            .log
            .iter()
            .filter(|e| match e.kind {
                EventKind::Cast { caster, missed, .. } => {
                    !missed
                        && (!winner_only
                            || arena.fighters[usize::try_from(caster.0).unwrap()].is_fighting())
                }
                _ => false,
            })
            .count()
    };
    assert_eq!(count(DEATH_SOUND), 1);
    assert!((casts(true)..=casts(false)).contains(&count(HIT_SOUND)));
}

/// Every hit point lost lands on one of the six parts the anatomy shows, bleeding
/// included.
#[test]
fn the_anatomy_counts_every_hit_point_lost() {
    use Location::{Arm, Body, Head, Leg};
    let parts = [
        Head,
        Body,
        Arm(Side::Left),
        Arm(Side::Right),
        Leg(Side::Left),
        Leg(Side::Right),
    ];
    let mut bled = false;
    for seed in 0..20 {
        let mut screen = screen(seed);
        screen.skip();
        let arena = &screen.fight().arena;
        bled |= arena
            .log
            .iter()
            .any(|e| matches!(e.kind, EventKind::Bled { damage, .. } if damage > 0));
        for f in &arena.fighters {
            let total: u32 = parts
                .iter()
                .map(|&p| part_damage(&arena.log, f.id, p))
                .sum();
            // A beheading kills whatever HP were left: no blow takes them.
            let beheaded = arena.log.iter().any(|e| {
                e.kind
                    == EventKind::Sever {
                        fighter: f.id,
                        part: Head,
                    }
            });
            if beheaded {
                assert!(total <= f.stats.hp, "seed {seed}");
            } else {
                assert_eq!(total, f.stats.hp - f.hp, "seed {seed}");
            }
        }
    }
    assert!(bled, "no fight bled");
}

/// In the standard duel of seed 1087, fighter 1's Tir précis takes 29 HP off fighter
/// 0's body at tick 36 and stuns it: its damage and its stun rise over fighter 0
/// once the blow lands, then fade away; the feed tells the blow, the stun and the
/// knock-out.
#[test]
fn a_hit_shows_its_damage_over_its_target_and_in_the_feed() {
    use crate::fight_view::POPUP_SECONDS;

    let mut screen = screen(1087);
    while screen.fight().arena.log.is_empty() {
        screen.advance(1.0 / 60.0);
    }
    let words = |screen: &CombatScreen| -> Vec<(FighterId, String, Tone)> {
        screen
            .fight()
            .shown_popups()
            .into_iter()
            .map(|(_, p)| (p.fighter, p.text.clone(), p.tone))
            .collect()
    };
    // Still before the impact.
    assert_eq!(screen.fight().popups.len(), 2);
    assert_eq!(words(&screen), Vec::new());
    for _ in 0..10 {
        screen.advance(1.0 / 60.0);
    }
    assert_eq!(
        words(&screen),
        [
            (FighterId(0), "-29".to_owned(), Tone::Damage),
            (FighterId(0), "étourdi".to_owned(), Tone::Out)
        ]
    );
    let shown = screen.fight().shown_popups();
    assert!(
        shown[1].1.lift() >= shown[0].1.lift() + 1.0,
        "stacked over the first"
    );
    let lines = screen.fight().feed(6);
    assert_eq!(
        lines,
        [
            "combattant 1 : Tir précis sur combattant 0, -29 PV (corps)",
            "combattant 0 est étourdi."
        ]
    );
    for _ in 0..60 {
        screen.advance(POPUP_SECONDS / 60.0);
    }
    assert_eq!(screen.fight().popups, Vec::new());
    screen.skip();
    assert_eq!(screen.fight().feed(6)[2], "combattant 0 est mis K.-O.");
    assert_eq!(screen.fight().popups, Vec::new());
}

/// Whenever they come, two words over a fighter are a line apart at least.
#[test]
fn words_over_a_fighter_never_overlap() {
    let mut stacked = 0;
    for seed in 0..20 {
        let mut screen = screen(seed);
        while screen.fight().running() {
            screen.advance(1.0 / 60.0);
            let shown = screen.fight().shown_popups();
            for (n, (_, a)) in shown.iter().enumerate() {
                for (_, b) in &shown[..n] {
                    if a.fighter == b.fighter {
                        stacked += 1;
                        let apart = (a.lift() - b.lift()).abs();
                        assert!(apart > 0.98, "seed {seed}: {a:?} over {b:?}");
                    }
                }
            }
        }
    }
    assert!(stacked > 0, "no words stacked");
}

/// A stunned fighter tells how long it stays down, a bleeding part how long it bleeds.
#[test]
fn the_gauges_tell_what_lasts_on_a_fighter() {
    use lanista_core::fighter::Lasting;

    let mut f = random_duel(&DesignData::load().unwrap(), 7).fighters[0].clone();
    assert_eq!(states(&f), Vec::new());
    f.stunned_ticks = 45;
    f.effects.push(Lasting {
        effect: Effect::Bleeding {
            part: Location::Leg(Side::Left),
            source: FighterId(1),
        },
        ticks_left: 30,
    });
    let lines: Vec<_> = states(&f).into_iter().map(|(l, w, _)| (l, w)).collect();
    assert_eq!(
        lines,
        [
            ("Étourdi, 1,5 s".to_owned(), false),
            ("Saigne : jambe gauche, 1,0 s".to_owned(), true)
        ]
    );
    assert!(
        states(&f)[1]
            .2
            .starts_with("Cette partie du corps perd des PV")
    );
}

/// Held, the fights stand still; a step plays each to its next decision; let go,
/// they end as simulated.
#[test]
fn a_held_fight_steps_one_decision_at_a_time() {
    let mut screen = screen(42);
    screen.entrance = None;
    screen.fatal_blow = None;
    for _ in 0..10 {
        screen.play(1.0 / 60.0);
    }
    screen.hold(true);
    let tick = screen.fight().arena.tick;
    for _ in 0..60 {
        screen.play(1.0 / 60.0);
    }
    assert_eq!(screen.fight().arena.tick, tick);
    screen.step();
    for _ in 0..60 {
        screen.play(1.0 / 60.0);
    }
    let next = (tick / TICKS_PER_DECISION + 1) * TICKS_PER_DECISION;
    assert_eq!(screen.fight().arena.tick, next);
    screen.hold(false);
    while screen.running() {
        screen.play(1.0 / 60.0);
    }
    assert_same_fight(&screen, 42);
}

/// The knock-out of seed 1087 slows the fight down for a real second.
#[test]
fn a_knock_out_slows_the_fight_down_for_a_second() {
    let mut screen = screen(1087);
    screen.entrance = None;
    while screen.slow_motion == 0.0 {
        assert!(screen.running(), "no slow motion");
        screen.play(1.0 / 60.0);
    }
    assert!(
        screen
            .fight()
            .arena
            .log
            .iter()
            .any(|e| matches!(e.kind, EventKind::KnockedOut { .. }))
    );
    let tick = screen.fight().arena.tick;
    screen.speed = 1.0;
    // A real second at a quarter speed: a quarter of a fight second at most.
    for _ in 0..30 {
        screen.play(1.0 / 60.0);
    }
    assert!(screen.fight().arena.tick <= tick + TICKS_PER_SECOND / 4);
    for _ in 0..60 {
        screen.play(1.0 / 60.0);
    }
    assert_eq!(screen.slow_motion, 0.0);
}

#[test]
fn skipping_gives_the_same_result() {
    for seed in SEEDS {
        let mut screen = screen(seed);
        for _ in 0..30 {
            screen.advance(1.0 / 60.0);
        }
        screen.skip();
        assert_same_fight(&screen, seed);
    }
}
