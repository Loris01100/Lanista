//! One fight shown on screen, a duel or a melee: its logic runs at its fixed tick rate,
//! fighters are drawn as animated sprites at positions interpolated between the last
//! two ticks. The same drawing serves the big view and the thumbnails.

use lanista_core::ai::{self, CombatAi};
use lanista_core::combat::{self, Arena, RADIUS};
use lanista_core::design_data::DesignData;
use lanista_core::duel::ais;
use lanista_core::fighter::career::Record;
use lanista_core::fighter::injury::Location;
use lanista_core::fighter::{Effect, Fighter, FighterId};
use lanista_core::log::{EventKind, only_holds};
use lanista_core::melee::{in_danger, in_final, next_cut};
use macroquad::prelude::*;
use reesch::{Animation, AnimationEvent, AnimationPlayer, Assets, FixedStep};

use crate::arena_scene::{self, Setting};
use crate::fighter_sprite::{
    Dress, IDLE_SECONDS, Missing, Placement, SHEET, SPRITE_SIZE, draw_fighter,
};
use crate::lang::tr;
use crate::texts::part_name;

// ponytail: placeholder sounds; per-spell and per-class sounds in `data/` later.
pub const HIT_SOUND: &str = "placeholder/hit.wav";
pub const DEATH_SOUND: &str = "placeholder/death.wav";
/// A net, two images side by side: open in flight, then over the fighter it holds.
pub const NET: &str = "effects/net.png";
/// A mine on the floor, and its heart, red once armed.
const MINE: Color = Color::new(0.25, 0.22, 0.2, 1.0);
const MINE_ARMED: Color = Color::new(0.85, 0.15, 0.1, 1.0);
/// A trap, unseen by its layer's opponents but by the spectator, and its jaws once armed.
const TRAP: Color = Color::new(0.45, 0.4, 0.3, 0.6);
const TRAP_ARMED: Color = Color::new(0.75, 0.7, 0.6, 0.9);
/// The ring under the club's fighters.
const CLUB: Color = Color::new(1.0, 0.82, 0.25, 0.9);
/// The line between two allies.
const PACT: Color = Color::new(0.55, 0.8, 1.0, 0.8);
/// The damage gauge over a melee fighter: safe, or out if the check came now.
const SAFE: Color = Color::new(0.35, 0.8, 0.35, 1.0);
const DANGER: Color = Color::new(0.9, 0.2, 0.15, 1.0);
const GAUGE_BACK: Color = Color::new(0.1, 0.08, 0.07, 0.8);
/// The damage gauge's size and its height over a fighter's center, in meters.
const GAUGE_SIZE: (f32, f32) = (0.9, 0.12);
const GAUGE_RISE: f32 = 0.95;
// ponytail: blood drawn with shapes until the real sprites bring a stain.
// Opaque, so overlapping blots make one even stain.
const BLOOD: Color = Color::new(0.45, 0.03, 0.03, 1.0);
/// Seconds a blood stain takes to spread, at fight speed.
const BLOOD_SPREAD_SECONDS: f32 = 1.2;
/// Radius of a fully spread stain, in meters.
const BLOOD_RADIUS: f32 = 0.7;
/// The stain sits this far below the fighter's center, under the body lying down, in meters.
const BLOOD_DROP: f32 = 0.25;
/// Share of a full stain under a fighter still bleeding.
const BLEEDING_SPREAD: f32 = 0.3;
/// Smaller blots around the stain: offset from its center and radius, as shares of
/// `BLOOD_RADIUS`. Mirrored for every other fighter so two stains differ.
const BLOOD_BLOTS: [(f32, f32, f32); 4] = [
    (0.0, 0.0, 1.0),
    (0.7, 0.35, 0.55),
    (-0.55, 0.5, 0.45),
    (0.2, -0.7, 0.4),
];
/// Brightness of a dead fighter's sprite once it lies down, a share of its tints.
const DEAD_SHADE: f32 = 0.6;
/// Brightness of a fighter out of the fight standing: it gave up or was eliminated.
const OUT_SHADE: f32 = 0.75;
/// Seconds a word over a fighter lasts, at fight speed.
pub const POPUP_SECONDS: f32 = 1.2;
/// A hit's words wait for the impact frame of its cast: two frames of 0.06 s.
const IMPACT_DELAY: f32 = 0.12;
/// Where a word appears over a fighter's center, in meters.
const POPUP_START: f32 = 1.15;
/// How far a word rises in its life, in lines of its text: whatever the zoom, two words
/// a line apart do not overlap.
const POPUP_CLIMB: f32 = 1.5;

/// Seconds a fighter pulled or rushing takes to slide to where it already is in the
/// fight, at fight speed: the move itself takes one tick, too short to be seen.
const SLIDE_SECONDS: f32 = 0.25;
/// Seconds before a net thrown leaves the hand, after the throw's impact image, and the
/// seconds it then flies, at fight speed: in the fight, it holds its target at once.
const NET_LEAVES: f32 = 0.18;
const NET_FLIGHT: f32 = 0.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Idle,
    Move,
    Cast,
    Death,
    /// Stunned, knocked out, maimed or left for dead: lying down, alive.
    Down,
}

/// What a fighter is showing: its pose and how far into its animation.
pub struct Look {
    pub pose: Pose,
    player: AnimationPlayer,
    /// Seconds since the death was shown, for the blood stain; `None` while alive.
    pub dead_for: Option<f32>,
    /// The cast being shown missed: no hit sound at its impact.
    missed: bool,
    /// The cast being shown throws a mine, a trap or a net, or rushes: the images of the
    /// fifth row if its look has them.
    pub special: bool,
    /// Pulled or rushing (`EventKind::Pull`, `EventKind::Rush`): where it was from where it
    /// is, in meters, and the seconds since, until it is drawn in place again
    /// (`SLIDE_SECONDS`).
    slid: Option<(Vec2, f32)>,
    /// The net thrown at it, flying or holding it.
    net: Option<Net>,
}

/// A net thrown at a fighter, by a spell that only holds.
#[derive(Debug, Clone, Copy)]
struct Net {
    thrower: FighterId,
    /// Seconds since it was thrown.
    age: f32,
    caught: bool,
}

impl Net {
    /// How far it is on its way to its target, from 0 to 1; `None` still in the hand.
    fn flown(self) -> Option<f32> {
        (self.age >= NET_LEAVES).then(|| ((self.age - NET_LEAVES) / NET_FLIGHT).min(1.0))
    }

    fn landed(self) -> bool {
        self.age >= NET_LEAVES + NET_FLIGHT
    }
}

/// Whether `fighter`'s spell `spell` rushes at its target (`SpellData::rushes`).
fn rushes(arena: &Arena, fighter: FighterId, spell: usize) -> bool {
    arena
        .fighter(fighter)
        .and_then(|f| f.spells.get(spell))
        .is_some_and(|s| s.rushes.is_some())
}

impl Look {
    /// How far from its place it is drawn, still sliding there after a pull or a rush.
    fn slide(&self) -> Vec2 {
        self.slid.map_or(Vec2::ZERO, |(from, age)| {
            from * (1.0 - age / SLIDE_SECONDS).max(0.0)
        })
    }

    fn show(&mut self, pose: Pose) {
        if self.pose != pose {
            self.pose = pose;
            self.player = AnimationPlayer::default();
        }
    }
}

/// Who is who in a watched fight.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cast {
    /// Each fighter's name, in the arena's order; « combattant n » for one missing.
    pub names: Vec<String>,
    /// The club's fighters, ringed.
    pub club: Vec<FighterId>,
    /// Those the arena kills who survive the fatal blow, once the fight is over: they
    /// fall and lie down alive, without bleeding out.
    pub survivors: Vec<FighterId>,
    /// Each fighter's Elo in the fight's colosseum, in the arena's order; `None` for one
    /// unranked.
    pub elos: Vec<Option<i32>>,
    /// How each fighter comes in, in the arena's order, told before the first tick;
    /// none for a fighter missing.
    pub intros: Vec<Intro>,
    /// The decor around them.
    pub setting: Setting,
}

/// A fighter as the presentation tells it, as it went in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Intro {
    /// Its stage name, without its class.
    pub name: String,
    pub class: String,
    pub loadout: String,
    pub season: Record,
    pub career: Record,
    pub no_armour: bool,
}

/// How a fight ended for the club.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// One of its fighters won.
    Victory,
    /// An opponent won.
    Defeat,
    /// Nobody won: all out, or the time ran out.
    NoWinner,
}

/// How a fighter went out of a fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WayOut {
    Dead,
    Beheaded,
    Severed,
    LeftForDead,
    KnockedOut,
    GaveUp,
    Eliminated,
}

impl WayOut {
    /// In the order a melee's result counts them.
    const ALL: [Self; 7] = [
        Self::Dead,
        Self::Beheaded,
        Self::Severed,
        Self::LeftForDead,
        Self::KnockedOut,
        Self::GaveUp,
        Self::Eliminated,
    ];

    /// The key of the sentence telling a fighter went out this way.
    fn told(self) -> &'static str {
        match self {
            Self::Dead => "out-dead",
            Self::Beheaded => "out-beheaded",
            Self::Severed => "out-severed",
            Self::LeftForDead => "out-left-for-dead",
            Self::KnockedOut => "out-knocked-out",
            Self::GaveUp => "out-gave-up",
            Self::Eliminated => "out-eliminated",
        }
    }

    /// The key of how many went out this way.
    fn counted(self) -> &'static str {
        match self {
            Self::Dead => "out-count-dead",
            Self::Beheaded => "out-count-beheaded",
            Self::Severed => "out-count-severed",
            Self::LeftForDead => "out-count-left-for-dead",
            Self::KnockedOut => "out-count-knocked-out",
            Self::GaveUp => "out-count-gave-up",
            Self::Eliminated => "out-count-eliminated",
        }
    }
}

/// What a word over a fighter tells, for its color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Hit points lost to a hit or a mine.
    Damage,
    Miss,
    /// A wound that lasts, or the hit points it takes.
    Wound,
    /// Down or out of the fight.
    Out,
}

/// A word over a fighter for a moment: the damage of a hit, a miss, a wound.
#[derive(Debug, Clone, PartialEq)]
pub struct Popup {
    pub fighter: FighterId,
    pub text: String,
    pub tone: Tone,
    /// Seconds since it appeared, at fight speed; below 0 until its hit's impact.
    pub age: f32,
    /// The line it appears on over the fighter, 0 the lowest.
    row: u16,
}

impl Popup {
    /// How high it is over where words appear, in lines of its text.
    #[must_use]
    pub fn lift(&self) -> f32 {
        POPUP_CLIMB * self.age / POPUP_SECONDS + f32::from(self.row)
    }

    /// Puts it on the lowest line where it overlaps none of `others`, now or later: all
    /// rise at the same pace.
    fn settle<'a>(&mut self, others: impl Iterator<Item = &'a Self> + Clone) {
        let overlaps = |p: &Self| (p.lift() - self.lift()).abs() < 0.99;
        if others.clone().any(overlaps) {
            self.row += 1;
            self.settle(others);
        }
    }

    /// How opaque it is: fully, then fading out over the last third of its life.
    #[must_use]
    pub fn fade(&self) -> f32 {
        let left = 1.0 - self.age / POPUP_SECONDS;
        (left * 3.0).clamp(0.0, 1.0)
    }
}

pub struct FightView {
    pub arena: Arena,
    pub cast: Cast,
    /// The words over the fighters, the oldest first.
    pub popups: Vec<Popup>,
    ais: Vec<Box<dyn CombatAi>>,
    step: FixedStep,
    /// Fighter positions before the last tick, to interpolate from.
    previous: Vec<combat::Vec2>,
    /// Log events already turned into animations.
    seen_events: usize,
    pub looks: Vec<Look>,
    /// The tick the fight is held at, if any: no tick is played from it on, and once
    /// there nothing moves.
    pub hold_at: Option<u32>,
    animations: [Animation; 5],
    /// Share of their walk in from the door the fighters have done, before the first
    /// tick (`FightView::walk_in`); `None` in place.
    walk_in: Option<f32>,
}

impl FightView {
    /// Shows `arena` from where it is, with `cast`.
    #[must_use]
    pub fn new(arena: Arena, cast: Cast) -> Self {
        let animation = |row: u16, frame_time, looping| Animation {
            first: row * SHEET.columns,
            frames: 4,
            frame_time,
            looping,
            markers: Vec::new(),
        };
        let looks = arena
            .fighters
            .iter()
            .map(|_| Look {
                pose: Pose::Idle,
                player: AnimationPlayer::default(),
                dead_for: None,
                missed: false,
                special: false,
                slid: None,
                net: None,
            })
            .collect();
        Self {
            ais: ais(&arena),
            previous: positions(&arena),
            arena,
            cast,
            popups: Vec::new(),
            step: FixedStep::new(combat::TICKS_PER_SECOND),
            seen_events: 0,
            looks,
            walk_in: None,
            hold_at: None,
            // Same order as `Pose`.
            animations: [
                animation(0, IDLE_SECONDS, true),
                animation(1, 0.1, true),
                Animation {
                    markers: vec![(2, "impact".into())],
                    ..animation(2, 0.06, false)
                },
                animation(3, 0.15, false),
                // ponytail: the death row until the real sprites bring a stunned pose.
                animation(3, 0.1, false),
            ],
        }
    }

    #[must_use]
    pub fn running(&self) -> bool {
        !self.arena.is_over() && self.arena.tick < self.arena.max_ticks
    }

    /// Whether the fight has reached the tick it is held at.
    fn held(&self) -> bool {
        self.hold_at.is_some_and(|t| self.arena.tick >= t)
    }

    /// Plays the rest of the fight at once, without drawing it.
    pub fn skip(&mut self) {
        let ticks = self.arena.max_ticks;
        combat::run(&mut self.arena, &mut self.ais, ticks);
        self.previous = positions(&self.arena);
        // No cast animation nor word for hits nobody saw.
        self.seen_events = self.arena.log.len();
        self.popups.clear();
    }

    /// Plays the ticks due after `dt` seconds of fight time, then animates;
    /// returns the sounds to play. No macroquad call, so tests can drive it.
    pub fn advance(&mut self, dt: f32) -> Vec<&'static str> {
        if self.held() {
            return Vec::new();
        }
        for _ in 0..self.step.advance(f64::from(dt)) {
            if !self.running() || self.held() {
                break;
            }
            self.previous = positions(&self.arena);
            combat::tick(&mut self.arena, &mut self.ais);
        }
        if !self.running() {
            // Nothing moves any more: stop interpolating.
            self.previous = positions(&self.arena);
        }
        self.animate(dt)
    }

    /// Returns the sounds to play: a hit at each impact frame of a cast that hit,
    /// a cry at each death. A survivor of the fatal blow falls without one.
    /// Each new hit, wound or fall puts its word over the fighter.
    fn animate(&mut self, dt: f32) -> Vec<&'static str> {
        let mut sounds = Vec::new();
        for popup in &mut self.popups {
            popup.age += dt;
        }
        self.popups.retain(|p| p.age < POPUP_SECONDS);
        for look in &mut self.looks {
            look.slid = look
                .slid
                .map(|(from, age)| (from, age + dt))
                .filter(|&(_, age)| age < SLIDE_SECONDS);
        }
        self.follow_nets(dt);
        // A cast resolves within one tick: the log, not `action`, shows it.
        for event in &self.arena.log[self.seen_events..] {
            if let EventKind::Cast {
                caster,
                missed,
                spell,
                ..
            } = event.kind
                && let Some(look) = index(caster.0).and_then(|i| self.looks.get_mut(i))
            {
                look.pose = Pose::Cast;
                look.player = AnimationPlayer::default();
                let throws = only_holds(&self.arena, caster, spell);
                look.special = throws || rushes(&self.arena, caster, spell);
                look.missed = missed || throws;
            }
            if let EventKind::Lay { fighter, .. } = event.kind
                && let Some(look) = index(fighter.0).and_then(|i| self.looks.get_mut(i))
            {
                look.pose = Pose::Cast;
                look.player = AnimationPlayer::default();
                look.missed = true;
                look.special = true;
            }
            // A rush that strikes has its cast next, with its hit sound.
            let carried = match event.kind {
                EventKind::Pull { caster, target, .. } => Some((caster, target)),
                EventKind::Rush { caster, .. } => Some((caster, caster)),
                _ => None,
            };
            if let Some((caster, moved)) = carried {
                if let Some(look) = index(caster.0).and_then(|i| self.looks.get_mut(i)) {
                    look.pose = Pose::Cast;
                    look.player = AnimationPlayer::default();
                    // No hit sound.
                    look.missed = true;
                    look.special = matches!(event.kind, EventKind::Rush { .. });
                }
                // ponytail: only a move of the last tick slides; with several ticks a
                // frame (fast speeds), an earlier one jumps.
                if let Some(t) = index(moved.0)
                    && let (Some(from), Some(f)) =
                        (self.previous.get_mut(t), self.arena.fighters.get(t))
                {
                    let offset = vec2(to_f32(from.x - f.position.x), to_f32(from.y - f.position.y));
                    self.looks[t].slid = Some((offset, 0.0));
                    // The slide replaces the interpolation of that tick.
                    *from = f.position;
                }
            }
            if let Some((fighter, text, tone, delay)) = popup(event.kind) {
                let mut popup = Popup {
                    fighter,
                    text,
                    tone,
                    age: -delay,
                    row: 0,
                };
                popup.settle(self.popups.iter().filter(|p| p.fighter == fighter));
                self.popups.push(popup);
            }
        }
        self.seen_events = self.arena.log.len();

        for (fighter, look) in self.arena.fighters.iter().zip(&mut self.looks) {
            let casting = look.pose == Pose::Cast && !look.player.is_finished(&self.animations[2]);
            let survives = self.cast.survivors.contains(&fighter.id);
            let pose = if !fighter.is_alive() && !survives {
                Pose::Death
            } else if !fighter.is_alive()
                || (!fighter.is_standing() && !fighter.surrendered && !fighter.eliminated)
            {
                Pose::Down
            } else if casting {
                Pose::Cast
            } else if matches!(fighter.action, ai::Action::Move(_)) {
                Pose::Move
            } else {
                Pose::Idle
            };
            if pose == Pose::Death && look.pose != Pose::Death {
                sounds.push(DEATH_SOUND);
            }
            if pose == Pose::Death {
                look.dead_for = Some(look.dead_for.map_or(0.0, |t| t + dt));
            }
            look.show(pose);
            let events = look.player.advance(&self.animations[pose as usize], dt);
            if events.contains(&AnimationEvent::Marker("impact")) && !look.missed {
                sounds.push(HIT_SOUND);
            }
        }
        sounds
    }

    /// Ages the nets thrown, those of the new events included, and takes away the ones
    /// that landed beside their target or no longer hold it.
    fn follow_nets(&mut self, dt: f32) {
        for net in self.looks.iter_mut().filter_map(|l| l.net.as_mut()) {
            net.age += dt;
        }
        for event in &self.arena.log[self.seen_events..] {
            match event.kind {
                EventKind::Cast {
                    caster,
                    target,
                    spell,
                    missed,
                    ..
                } if only_holds(&self.arena, caster, spell) => {
                    if let Some(look) = index(target.0).and_then(|i| self.looks.get_mut(i))
                        && !(missed && look.net.is_some_and(|n| n.caught))
                    {
                        look.net = Some(Net {
                            thrower: caster,
                            age: 0.0,
                            caught: !missed,
                        });
                    }
                }
                // Out of the net, or in a trap instead.
                EventKind::Blast { target, .. } => {
                    if let Some(look) = index(target.0).and_then(|i| self.looks.get_mut(i)) {
                        look.net = None;
                    }
                }
                _ => {}
            }
        }
        for (fighter, look) in self.arena.fighters.iter().zip(&mut self.looks) {
            look.net = look
                .net
                .filter(|n| !n.landed() || (n.caught && fighter.trapped().is_some()));
        }
    }

    /// Shows the fighters `share` of their walk in from the nearest door, walking,
    /// before the first tick; 1 puts them in place, at rest.
    pub fn walk_in(&mut self, share: f32, dt: f32) {
        let walking = share < 1.0;
        self.walk_in = walking.then_some(share);
        let pose = if walking { Pose::Move } else { Pose::Idle };
        for look in &mut self.looks {
            look.show(pose);
            look.player.advance(&self.animations[pose as usize], dt);
        }
    }

    /// Where fighter `f` walks in from: the nearest door, or off the nearest side wall
    /// in an arena without one.
    fn entry(&self, f: &Fighter) -> Vec2 {
        let at = f.position;
        let far = |p: &combat::Vec2| (p.x - at.x).abs() + (p.y - at.y).abs();
        let door = self
            .arena
            .doors()
            .into_iter()
            .min_by(|a, b| far(a).total_cmp(&far(b)));
        let from = door.unwrap_or_else(|| {
            let side = if at.x < self.arena.width / 2.0 {
                -1.0
            } else {
                self.arena.width + 1.0
            };
            combat::Vec2::new(side, at.y)
        });
        vec2(to_f32(from.x), to_f32(from.y))
    }

    /// Where fighter `id` stands once in, before the first tick.
    #[must_use]
    pub fn place(&self, id: FighterId) -> Option<Vec2> {
        let at = self.arena.fighter(id)?.position;
        Some(vec2(to_f32(at.x), to_f32(at.y)))
    }

    /// How the result names fighter `id`.
    #[must_use]
    pub fn name(&self, id: FighterId) -> String {
        index(id.0)
            .and_then(|i| self.cast.names.get(i))
            .cloned()
            .unwrap_or_else(|| tr!("fighter-number", number = id.0))
    }

    /// "Flamma (Chasseur) · Elo 1520": the fighter's name with its Elo, when ranked.
    pub fn name_and_elo(&self, id: FighterId) -> String {
        let name = self.name(id);
        match index(id.0).and_then(|i| self.cast.elos.get(i).copied().flatten()) {
            Some(elo) => tr!("fighter-elo", name = name.as_str(), elo = elo),
            None => name,
        }
    }

    /// The fighter still fighting once the fight is over.
    fn winner(&self) -> Option<&Fighter> {
        if !self.arena.is_over() {
            return None;
        }
        self.arena.fighters.iter().find(|f| f.is_fighting())
    }

    /// How the fight ended for the club: `None` when none of its fighters is in it.
    #[must_use]
    pub fn verdict(&self) -> Option<Verdict> {
        if self.cast.club.is_empty() {
            return None;
        }
        Some(match self.winner() {
            Some(winner) if self.cast.club.contains(&winner.id) => Verdict::Victory,
            Some(_) => Verdict::Defeat,
            None => Verdict::NoWinner,
        })
    }

    /// How fighter `f` went out of the fight, the gravest way first, as the club's fight
    /// lines tell it; `None` while it fights.
    fn way_out(&self, f: &Fighter) -> Option<WayOut> {
        let survived = self.cast.survivors.contains(&f.id);
        Some(match f.severed {
            Some(Location::Head) => WayOut::Beheaded,
            _ if !f.is_alive() && !survived => WayOut::Dead,
            Some(_) => WayOut::Severed,
            None if !f.is_alive() => WayOut::LeftForDead,
            None if f.knocked_out => WayOut::KnockedOut,
            None if f.surrendered => WayOut::GaveUp,
            None if f.eliminated => WayOut::Eliminated,
            None => return None,
        })
    }

    /// The fight's outcome, in sentences: who won, the opponent told as such when the
    /// club fights, then how each of the others went out in a duel, how many went out
    /// each way in a melee.
    #[must_use]
    pub fn result(&self) -> Vec<String> {
        if !self.arena.is_over() {
            return vec![tr!("result-time-up")];
        }
        let winner = self.winner().map_or_else(
            || tr!("result-no-winner"),
            |winner| {
                let name = self.name(winner.id);
                let opponent = !self.cast.club.is_empty() && !self.cast.club.contains(&winner.id);
                let name = if opponent {
                    tr!("result-opponent", name = name)
                } else {
                    name
                };
                tr!("result-winner", winner = name)
            },
        );
        let out: Vec<(&Fighter, WayOut)> = self
            .arena
            .fighters
            .iter()
            .filter_map(|f| self.way_out(f).map(|way| (f, way)))
            .collect();
        let mut lines = vec![winner];
        if self.arena.fighters.len() > 2 {
            let counts: Vec<String> = WayOut::ALL
                .into_iter()
                .filter_map(|way| {
                    let count = out.iter().filter(|(_, w)| *w == way).count();
                    (count > 0).then(|| tr!(way.counted(), count = count))
                })
                .collect();
            if !counts.is_empty() {
                lines.push(tr!("result-out", ways = counts.join(", ")));
            }
        } else {
            let told = out
                .iter()
                .map(|&(f, way)| tr!(way.told(), who = self.name(f.id)));
            lines.extend(told);
        }
        lines
    }

    /// What the next check of a melee holds, in words, for the player: when it comes,
    /// how many it puts out and the damage it takes to stay, then where each of the
    /// club's fighters stands; « Duel final » once the checks are over. Nothing in a
    /// duel, nor once the fight is over.
    #[must_use]
    pub fn elimination_lines(&self) -> Vec<String> {
        if !self.running() {
            return Vec::new();
        }
        let Some(cut) = next_cut(&self.arena) else {
            return if in_final(&self.arena) {
                vec![tr!("final-duel")]
            } else {
                Vec::new()
            };
        };
        let seconds = cut.ticks_left.div_ceil(combat::TICKS_PER_SECOND);
        let mut lines = vec![
            tr!("elimination-next", seconds = seconds, out = cut.out),
            tr!("elimination-threshold", threshold = cut.threshold),
        ];
        for &id in &self.cast.club {
            let Some(f) = self.arena.fighter(id).filter(|f| f.is_fighting()) else {
                continue;
            };
            lines.push(tr!(
                "elimination-standing",
                fighter = self.name(id),
                damage = f.round_damage,
                danger = if in_danger(&self.arena, f) {
                    "true"
                } else {
                    "false"
                }
            ));
        }
        lines
    }

    /// The last `count` moments of the fight, in sentences, the latest last: who hit
    /// whom with what, for how much and where, the misses, wounds, falls and pacts. In a
    /// melee the club fights, only those its fighters take part in.
    #[must_use]
    pub fn feed(&self, count: usize) -> Vec<String> {
        let melee = self.arena.fighters.len() > 2 && !self.cast.club.is_empty();
        let mut lines: Vec<String> = self
            .arena
            .log
            .iter()
            .rev()
            .filter_map(|e| self.told(e.kind))
            .filter(|(ids, _)| !melee || ids.iter().any(|id| self.cast.club.contains(id)))
            .map(|(_, line)| line)
            .take(count)
            .collect();
        lines.reverse();
        lines
    }

    /// The sentence the feed tells `kind` in and the fighters it is about; `None` for
    /// what it leaves out: each second of bleeding, the floor's elements, a mine or a
    /// trap laid, the death of one just beheaded.
    fn told(&self, kind: EventKind) -> Option<([FighterId; 2], String)> {
        let part = |p: Location| part_name(p).to_lowercase();
        Some(match kind {
            EventKind::Cast { caster, target, .. } => ([caster, target], self.told_cast(kind)),
            EventKind::Blast {
                owner,
                spell,
                target,
                damage,
                ..
            } => {
                let trap = self
                    .arena
                    .fighter(owner)
                    .and_then(|o| o.spells.get(spell))
                    .is_some_and(|s| s.trap.is_some());
                let key = if trap { "feed-trap" } else { "feed-blast" };
                (
                    [owner, target],
                    tr!(key, target = self.name(target), damage = damage),
                )
            }
            EventKind::Pull { caster, target, .. } | EventKind::Rush { caster, target, .. } => {
                ([caster, target], self.told_move(kind, caster, target))
            }
            EventKind::Afflicted { fighter, effect } => {
                ([fighter; 2], self.told_effect(fighter, effect))
            }
            EventKind::Freed { fighter } => {
                ([fighter; 2], tr!("feed-freed", who = self.name(fighter)))
            }
            EventKind::Stun { fighter } => {
                ([fighter; 2], tr!("feed-stunned", who = self.name(fighter)))
            }
            EventKind::Rise { fighter } => {
                ([fighter; 2], tr!("feed-rise", who = self.name(fighter)))
            }
            EventKind::Flee { fighter } => {
                ([fighter; 2], tr!("feed-flee", who = self.name(fighter)))
            }
            EventKind::Sever {
                fighter,
                part: Location::Head,
            } => ([fighter; 2], tr!("out-beheaded", who = self.name(fighter))),
            EventKind::Sever { fighter, part: at } => (
                [fighter; 2],
                tr!("feed-severed", who = self.name(fighter), part = part(at)),
            ),
            EventKind::Death { fighter } => {
                let f = self.arena.fighter(fighter)?;
                if f.severed == Some(Location::Head) {
                    return None;
                }
                let way = if self.cast.survivors.contains(&fighter) {
                    WayOut::LeftForDead
                } else {
                    WayOut::Dead
                };
                ([fighter; 2], tr!(way.told(), who = self.name(fighter)))
            }
            EventKind::Surrender { fighter } => (
                [fighter; 2],
                tr!(WayOut::GaveUp.told(), who = self.name(fighter)),
            ),
            EventKind::KnockedOut { fighter } => (
                [fighter; 2],
                tr!(WayOut::KnockedOut.told(), who = self.name(fighter)),
            ),
            EventKind::Eliminated { fighter } => (
                [fighter; 2],
                tr!(WayOut::Eliminated.told(), who = self.name(fighter)),
            ),
            EventKind::Pact { a, b } => {
                ([a, b], tr!("feed-pact", a = self.name(a), b = self.name(b)))
            }
            EventKind::PactBroken {
                a,
                b,
                betrayer: Some(betrayer),
            } => ([a, b], tr!("feed-betrayal", betrayer = self.name(betrayer))),
            EventKind::PactBroken {
                a,
                b,
                betrayer: None,
            } => (
                [a, b],
                tr!("feed-pact-ended", a = self.name(a), b = self.name(b)),
            ),
            EventKind::Bled { .. }
            | EventKind::Poisoned { .. }
            | EventKind::Gather { .. }
            | EventKind::Lay { .. } => {
                return None;
            }
        })
    }

    /// The feed's sentence for `kind`, `caster` pulling `target` or rushing at it.
    fn told_move(&self, kind: EventKind, caster: FighterId, target: FighterId) -> String {
        let key = match kind {
            EventKind::Rush { stopped: true, .. } => "feed-rush-stopped",
            EventKind::Rush { .. } => "feed-rushed",
            _ => "feed-pulled",
        };
        let (who, at) = (self.name(caster), self.name(target));
        tr!(key, caster = who, target = at)
    }

    /// The feed's sentence for `effect` just left on `fighter`.
    fn told_effect(&self, fighter: FighterId, effect: Effect) -> String {
        let who = self.name(fighter);
        match effect {
            Effect::Bleeding { part, .. } => {
                tr!(
                    "feed-bleeding",
                    who = who,
                    part = part_name(part).to_lowercase()
                )
            }
            Effect::Blinded { percent } => tr!("feed-blinded", who = who, percent = percent),
            Effect::Trapped { damage_percent } => {
                tr!("feed-trapped", who = who, percent = damage_percent)
            }
            Effect::Poisoned { hp_percent, .. } => {
                tr!("feed-poisoned", who = who, percent = hp_percent)
            }
            Effect::Paralysed => tr!("feed-paralysed", who = who),
        }
    }

    /// The feed's sentence for cast `kind`: who cast what on whom, missed or for how
    /// many HP, and where it landed in an arena with rules.
    fn told_cast(&self, kind: EventKind) -> String {
        let EventKind::Cast {
            caster,
            target,
            spell,
            damage,
            missed,
            part,
        } = kind
        else {
            return String::new();
        };
        let caught = only_holds(&self.arena, caster, spell);
        let spell = self
            .arena
            .fighter(caster)
            .and_then(|f| f.spells.get(spell))
            .map_or_else(String::new, |s| s.name.clone());
        let (caster, target) = (self.name(caster), self.name(target));
        match (missed, part) {
            // A net takes no HP: what it does is told next.
            (false, _) if caught => {
                tr!(
                    "feed-caught",
                    caster = caster,
                    spell = spell,
                    target = target
                )
            }
            (true, _) => tr!("feed-miss", caster = caster, spell = spell, target = target),
            (false, Some(part)) => tr!(
                "feed-hit-part",
                caster = caster,
                spell = spell,
                target = target,
                damage = damage,
                part = part_name(part).to_lowercase()
            ),
            (false, None) => tr!(
                "feed-hit",
                caster = caster,
                spell = spell,
                target = target,
                damage = damage
            ),
        }
    }

    /// The words over the fighters whose hit has landed, each with the point of the
    /// world it appears at, over its fighter; its text stands `Popup::lift` lines higher.
    #[must_use]
    pub fn shown_popups(&self) -> Vec<(Vec2, &Popup)> {
        let at = self.drawn_positions();
        self.popups
            .iter()
            .filter(|p| p.age >= 0.0)
            .filter_map(|p| {
                let place = index(p.fighter.0).and_then(|i| at.get(i))?;
                Some((vec2(place.x, place.y - POPUP_START), p))
            })
            .collect()
    }

    /// The world area to show: the floor and a meter around it.
    #[must_use]
    pub fn world(&self) -> Rect {
        let (width, height) = (to_f32(self.arena.width), to_f32(self.arena.height));
        Rect::new(-1.0, -1.0, width + 2.0, height + 2.0)
    }

    /// The floor alone, in the world.
    #[must_use]
    pub fn floor(&self) -> Rect {
        Rect::new(
            0.0,
            0.0,
            to_f32(self.arena.width),
            to_f32(self.arena.height),
        )
    }

    /// The world area around the fighters still fighting; none once fewer than two are,
    /// the fight over.
    #[must_use]
    pub fn standing(&self) -> Option<Rect> {
        let places: Vec<Vec2> = self
            .drawn_positions()
            .into_iter()
            .zip(&self.arena.fighters)
            .filter(|(_, f)| f.is_fighting())
            .map(|(at, _)| at)
            .collect();
        if places.len() < 2 {
            return None;
        }
        let low = places.iter().fold(Vec2::INFINITY, |a, &p| a.min(p));
        let high = places.iter().fold(Vec2::NEG_INFINITY, |a, &p| a.max(p));
        let size = high - low;
        Some(Rect::new(low.x, low.y, size.x, size.y))
    }

    /// The world area a thumbnail shows: with the whole wall at the back, which rises over
    /// the meter around the floor, where the big view shows more of the stands.
    #[must_use]
    pub fn framed(&self) -> Rect {
        let world = self.world();
        Rect::new(world.x, world.y - 1.0, world.w, world.h + 1.0)
    }

    /// The fighters in the order they are drawn `at` their places: the dead first, so the
    /// living walk over them, then from the back to the front.
    fn drawn_order(&self, at: &[Vec2]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.arena.fighters.len()).collect();
        order.sort_by(|&a, &b| {
            let alive = |i: usize| self.arena.fighters[i].is_alive();
            alive(a).cmp(&alive(b)).then(at[a].y.total_cmp(&at[b].y))
        });
        order
    }

    /// Where each fighter is drawn now, between its last two positions, sliding after a
    /// pull or a rush (`Look::slide`), or on its way in from the door.
    fn drawn_positions(&self) -> Vec<Vec2> {
        let alpha = self.step.alpha();
        self.previous
            .iter()
            .zip(self.arena.fighters.iter().zip(&self.looks))
            .map(|(from, (f, look))| {
                let to = f.position;
                let at = vec2(
                    to_f32(from.x + (to.x - from.x) * alpha),
                    to_f32(from.y + (to.y - from.y) * alpha),
                ) + look.slide();
                self.walk_in
                    .map_or(at, |share| self.entry(f).lerp(at, share))
            })
            .collect()
    }

    /// The fighter drawn at `point` of the world, the one standing on top first.
    #[must_use]
    pub fn fighter_at(&self, point: Vec2) -> Option<FighterId> {
        let reach = SPRITE_SIZE / 2.0;
        let at = self.drawn_positions();
        self.drawn_order(&at)
            .into_iter()
            .rev()
            .find(|&i| (point.x - at[i].x).abs() <= reach && (point.y - at[i].y).abs() <= reach)
            .map(|i| self.arena.fighters[i].id)
    }

    /// Draws the fight in world coordinates, a camera on it: its arena in its
    /// setting (`arena_scene`), the mines, blood under the dead and those bleeding, the
    /// lines between allies, the rings under the club's fighters, then the fighters and
    /// the pillars, the dead first, those out of the fight dimmed.
    pub fn draw(&self, assets: &Assets, data: &DesignData) {
        arena_scene::draw_arena(assets, self.cast.setting, &self.arena);
        self.draw_mines();
        // Blood under everyone.
        for (fighter, look) in self.arena.fighters.iter().zip(&self.looks) {
            if let Some(dead_for) = look.dead_for {
                let x = to_f32(fighter.position.x);
                let y = to_f32(fighter.position.y) + BLOOD_DROP;
                draw_blood(x, y, blood_spread(dead_for), fighter.id.0 % 2 == 1);
            } else if fighter.is_fighting()
                && fighter
                    .effects
                    .iter()
                    .any(|l| matches!(l.effect, Effect::Bleeding { .. }))
            {
                let x = to_f32(fighter.position.x);
                let y = to_f32(fighter.position.y) + BLOOD_DROP;
                draw_blood(x, y, BLEEDING_SPREAD, fighter.id.0 % 2 == 1);
            }
        }
        let at = self.drawn_positions();
        let place = |id: FighterId| index(id.0).and_then(|i| at.get(i)).copied();
        for &(a, b) in &self.arena.pacts {
            if let (Some(a), Some(b)) = (place(a), place(b)) {
                draw_line(a.x, a.y, b.x, b.y, 0.06, PACT);
            }
        }
        let radius = to_f32(RADIUS) * 1.2;
        for &id in &self.cast.club {
            if let (Some(p), Some(f)) = (place(id), self.arena.fighter(id))
                && f.is_alive()
            {
                draw_circle_lines(p.x, p.y + radius * 0.5, radius, 0.08, CLUB);
            }
        }
        self.draw_gauges(&at);
        let rules = &data.fighter.appearance;
        let mut pillars: Vec<_> = self.arena.pillars.iter().collect();
        pillars.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut pillars = pillars.into_iter().peekable();
        for i in self.drawn_order(&at) {
            // Each pillar hides who stands behind it, not who stands before it.
            while let Some(pillar) =
                pillars.next_if(|p| self.arena.fighters[i].is_alive() && to_f32(p.y) < at[i].y)
            {
                arena_scene::draw_pillar(assets, self.cast.setting, pillar);
            }
            let fighter = &self.arena.fighters[i];
            let look = &self.looks[i];
            let animation = &self.animations[look.pose as usize];
            let lying = look.pose == Pose::Death && look.player.is_finished(animation);
            let aside = fighter.surrendered || fighter.eliminated;
            let flip_x = self.faces_left(i);
            let placement = Placement {
                x: at[i].x,
                y: at[i].y,
                frame: look.player.frame(animation),
                special: look.pose == Pose::Cast && look.special,
                flip_x,
                shade: if lying {
                    DEAD_SHADE
                } else if aside {
                    OUT_SHADE
                } else {
                    1.0
                },
                missing: Missing::of(fighter, flip_x),
            };
            let class = data.class(fighter.class);
            let dress = Dress {
                look: &fighter.appearance,
                class: class.map_or("", |c| c.key.as_str()),
                off_hand: fighter.off_hand,
                loadout: class
                    .and_then(|c| c.loadout(fighter.loadout))
                    .map_or("", |l| l.key.as_str()),
            };
            if !matches!(look.pose, Pose::Death | Pose::Down) {
                arena_scene::draw_shadow(assets, at[i]);
            }
            draw_fighter(assets, rules, &dress, &placement);
            // It lies down without it: the net is drawn over a fighter standing.
            if look.net.is_some_and(Net::landed) && fighter.is_standing() {
                draw_net(assets, at[i], 1, flip_x);
            }
        }
        for pillar in pillars {
            arena_scene::draw_pillar(assets, self.cast.setting, pillar);
        }
        self.draw_flying_nets(assets, &at);
    }

    /// The mines and traps on the floor, their heart shown once armed.
    fn draw_mines(&self) {
        for mine in &self.arena.mines {
            let (x, y) = (to_f32(mine.position.x), to_f32(mine.position.y));
            let radius = to_f32(self.arena.mine_rules.radius);
            let (body, armed) = if self.arena.trap_of(mine).is_some() {
                (TRAP, TRAP_ARMED)
            } else {
                (MINE, MINE_ARMED)
            };
            draw_circle(x, y, radius, body);
            if self.arena.tick >= mine.armed_at {
                draw_circle(x, y, radius * 0.4, armed);
            }
        }
    }

    /// The nets on their way from their thrower to their target, over everyone.
    fn draw_flying_nets(&self, assets: &Assets, at: &[Vec2]) {
        for (look, to) in self.looks.iter().zip(at) {
            if let Some(net) = look.net
                && !net.landed()
                && let Some(flown) = net.flown()
                && let Some(from) = index(net.thrower.0).and_then(|i| at.get(i))
            {
                draw_net(assets, from.lerp(*to, flown), 0, to.x < from.x);
            }
        }
    }

    /// Over each fighter still in a melee, before a check: the damage it dealt since the
    /// last one, full past what it takes to stay, red if the check would put it out.
    fn draw_gauges(&self, at: &[Vec2]) {
        let Some(cut) = next_cut(&self.arena).filter(|_| self.running()) else {
            return;
        };
        let (width, height) = GAUGE_SIZE;
        let needed = f64::from(cut.threshold) + 1.0;
        for (fighter, p) in self.arena.fighters.iter().zip(at) {
            if !fighter.is_fighting() {
                continue;
            }
            let share = to_f32((f64::from(fighter.round_damage) / needed).min(1.0));
            let danger = in_danger(&self.arena, fighter);
            let color = if danger { DANGER } else { SAFE };
            let (x, y) = (p.x - width / 2.0, p.y - GAUGE_RISE);
            draw_rectangle(x, y, width, height, GAUGE_BACK);
            draw_rectangle(x, y, width * share.max(0.08), height, color);
            // A shape too, for whoever cannot tell the red from the green.
            if danger {
                let (half, top) = (height * 1.5, y - height * 3.5);
                draw_triangle(
                    vec2(p.x - half, top),
                    vec2(p.x + half, top),
                    vec2(p.x, y - height * 0.5),
                    DANGER,
                );
            }
        }
    }

    /// Sprites face right: fighter `i` turns toward its nearest opponent still standing.
    fn faces_left(&self, i: usize) -> bool {
        let me = &self.arena.fighters[i];
        let nearest = self
            .arena
            .fighters
            .iter()
            .filter(|f| f.id != me.id && f.is_standing())
            .min_by(|a, b| {
                let d = |f: &lanista_core::fighter::Fighter| {
                    (f.position.x - me.position.x).abs() + (f.position.y - me.position.y).abs()
                };
                d(a).total_cmp(&d(b))
            });
        nearest.is_some_and(|f| f.position.x < me.position.x)
    }
}

/// How far a blood stain has spread `dead_for` seconds after the death, from 0 to 1:
/// fast at first, then slowing down (ease-out).
#[must_use]
pub fn blood_spread(dead_for: f32) -> f32 {
    let t = (dead_for / BLOOD_SPREAD_SECONDS).clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// A blood stain centered on (`x`, `y`), `spread` of its full size, mirrored if `mirror`.
fn draw_blood(x: f32, y: f32, spread: f32, mirror: bool) {
    let side = if mirror { -1.0 } else { 1.0 };
    let radius = BLOOD_RADIUS * spread;
    for (dx, dy, size) in BLOOD_BLOTS {
        draw_circle(
            x + side * dx * radius,
            y + dy * radius,
            size * radius,
            BLOOD,
        );
    }
}

/// The word `kind` puts over a fighter, its tone and how long it waits for its hit's
/// impact; `None` for what shows no word: a death has its cry, the rest its feed line.
fn popup(kind: EventKind) -> Option<(FighterId, String, Tone, f32)> {
    Some(match kind {
        EventKind::Cast {
            target,
            missed: true,
            ..
        } => (target, tr!("popup-miss"), Tone::Miss, IMPACT_DELAY),
        // A net takes no HP: its hold has its own word.
        EventKind::Cast { target, damage, .. } if damage > 0 => (
            target,
            tr!("popup-damage", damage = damage),
            Tone::Damage,
            IMPACT_DELAY,
        ),
        EventKind::Blast { target, damage, .. } => (
            target,
            tr!("popup-damage", damage = damage),
            Tone::Damage,
            0.0,
        ),
        EventKind::Bled {
            fighter, damage, ..
        }
        | EventKind::Poisoned {
            fighter, damage, ..
        } if damage > 0 => (
            fighter,
            tr!("popup-damage", damage = damage),
            Tone::Wound,
            0.0,
        ),
        EventKind::Pull { target, .. } => (target, tr!("popup-pulled"), Tone::Wound, 0.0),
        EventKind::Afflicted { fighter, effect } => {
            let key = match effect {
                Effect::Bleeding { .. } => "popup-bleeding",
                Effect::Blinded { .. } => "popup-blinded",
                Effect::Trapped { .. } => "popup-trapped",
                Effect::Poisoned { .. } => "popup-poisoned",
                Effect::Paralysed => "popup-paralysed",
            };
            (fighter, tr!(key), Tone::Wound, IMPACT_DELAY)
        }
        EventKind::Stun { fighter } => (fighter, tr!("popup-stunned"), Tone::Out, IMPACT_DELAY),
        EventKind::KnockedOut { fighter } => (fighter, tr!("popup-knocked-out"), Tone::Out, 0.0),
        EventKind::Surrender { fighter } => (fighter, tr!("popup-gave-up"), Tone::Out, 0.0),
        EventKind::Flee { fighter } => (fighter, tr!("popup-flee"), Tone::Out, IMPACT_DELAY),
        EventKind::Sever { fighter, part } => {
            let key = if part == Location::Head {
                "popup-beheaded"
            } else {
                "popup-severed"
            };
            (fighter, tr!(key), Tone::Wound, IMPACT_DELAY)
        }
        EventKind::Cast { .. }
        | EventKind::Bled { .. }
        | EventKind::Poisoned { .. }
        | EventKind::Death { .. }
        | EventKind::Rise { .. }
        | EventKind::Freed { .. }
        | EventKind::Eliminated { .. }
        | EventKind::Pact { .. }
        | EventKind::PactBroken { .. }
        | EventKind::Gather { .. }
        | EventKind::Rush { .. }
        | EventKind::Lay { .. } => return None,
    })
}

fn positions(arena: &Arena) -> Vec<combat::Vec2> {
    arena.fighters.iter().map(|f| f.position).collect()
}

fn index(id: u32) -> Option<usize> {
    usize::try_from(id).ok()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "screen coordinates, in meters: f32 is plenty"
)]
pub(crate) fn to_f32(meters: f64) -> f32 {
    meters as f32
}

/// Draws image `frame` of the net (`NET`) centered on `at`.
fn draw_net(assets: &Assets, at: Vec2, frame: u16, flip_x: bool) {
    if let Some(texture) = assets.try_texture(NET) {
        draw_texture_ex(
            texture,
            at.x - SPRITE_SIZE / 2.0,
            at.y - SPRITE_SIZE / 2.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(SPRITE_SIZE, SPRITE_SIZE)),
                source: Some(SHEET.frame_rect(frame)),
                flip_x,
                ..Default::default()
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lanista_core::duel::random_duel;

    #[test]
    fn blood_spreads_fast_then_slows_and_stops() {
        assert!(blood_spread(0.0).abs() < f32::EPSILON);
        let (early, late) = (blood_spread(0.3), blood_spread(0.9));
        assert!(early > 0.3 && late > early && late < 1.0, "{early} {late}");
        assert!((blood_spread(BLOOD_SPREAD_SECONDS) - 1.0).abs() < f32::EPSILON);
        assert!((blood_spread(10.0) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_melee_tells_its_next_elimination_and_where_the_club_stands() {
        use lanista_core::combat::{ArenaKind, Element, Floor};
        use lanista_core::melee::melee_arena;

        let data = DesignData::load().unwrap();
        let fighters = (0..20)
            .flat_map(|seed| random_duel(&data, seed).fighters)
            .take(20)
            .enumerate()
            .map(|(i, mut f)| {
                f.id = FighterId(u32::try_from(i).unwrap());
                f
            })
            .collect();
        let floor = Floor::new(ArenaKind::Sand, Element::Sand);
        let arena = melee_arena(fighters, floor, 1, &data.combat);
        let cast = Cast {
            names: vec!["Gladiateur n° 1".into()],
            club: vec![FighterId(0)],
            ..Cast::default()
        };
        let mut view = FightView::new(arena, cast);
        let lines = view.elimination_lines();
        assert_eq!(lines[0], "Élimination dans 15 s : 3 combattants sortent");
        assert!(lines[1].starts_with("Pour rester, plus de 0 dégât "));
        assert!(
            lines[2].starts_with("Gladiateur n° 1 : 0 dégât, "),
            "{lines:?}"
        );
        view.skip();
        assert_eq!(view.elimination_lines(), Vec::<String>::new());
        // A duel tells nothing.
        let duel = FightView::new(random_duel(&data, 1), Cast::default());
        assert_eq!(duel.elimination_lines(), Vec::<String>::new());
    }

    #[test]
    fn a_mine_laid_is_thrown_and_a_cast_is_not() {
        use lanista_core::log::Event;

        let data = DesignData::load().unwrap();
        let mut view = FightView::new(random_duel(&data, 3), Cast::default());
        let (caster, target) = (view.arena.fighters[0].id, view.arena.fighters[1].id);
        let lay = EventKind::Lay {
            fighter: caster,
            spell: 0,
        };
        view.arena.log.push(Event { tick: 0, kind: lay });
        // No hit sound for a throw.
        assert!(!view.animate(0.0).contains(&HIT_SOUND));
        assert_eq!(view.looks[0].pose, Pose::Cast);
        assert!(view.looks[0].special);
        let cast = EventKind::Cast {
            caster,
            target,
            spell: 0,
            damage: 1,
            missed: false,
            part: None,
        };
        view.arena.log.push(Event {
            tick: 0,
            kind: cast,
        });
        view.animate(0.0);
        assert!(!view.looks[0].special);
    }

    #[test]
    fn a_net_is_told_without_damage() {
        let data = DesignData::load().unwrap();
        let mut view = FightView::new(random_duel(&data, 3), Cast::default());
        let (caster, target) = (view.arena.fighters[0].id, view.arena.fighters[1].id);
        let net = data.classes[3].spells[0].clone();
        assert!(net.only_holds());
        view.arena.fighters[0].spells[0] = net;
        let cast = |damage, missed| EventKind::Cast {
            caster,
            target,
            spell: 0,
            damage,
            missed,
            part: None,
        };
        let told = view.told_cast(cast(0, false));
        assert!(told.ends_with(", touché"), "{told}");
        assert!(view.told_cast(cast(0, true)).ends_with(", raté"));
        assert!(popup(cast(0, false)).is_none());
        assert!(popup(cast(0, true)).is_some());
        assert!(popup(cast(1, false)).is_some());
    }

    #[test]
    fn a_net_flies_then_covers_its_target_until_it_is_free() {
        use lanista_core::fighter::Lasting;
        use lanista_core::log::Event;

        let data = DesignData::load().unwrap();
        let mut view = FightView::new(random_duel(&data, 3), Cast::default());
        let (caster, target) = (view.arena.fighters[0].id, view.arena.fighters[1].id);
        view.arena.fighters[0].spells[0] = data.classes[3].spells[0].clone();
        let throw = |view: &mut FightView, missed| {
            let kind = EventKind::Cast {
                caster,
                target,
                spell: 0,
                damage: 0,
                missed,
                part: None,
            };
            view.arena.log.push(Event { tick: 0, kind });
            view.animate(0.0)
        };
        let hold = |view: &mut FightView| {
            view.arena.fighters[1].effects = vec![Lasting {
                effect: Effect::Trapped { damage_percent: 30 },
                ticks_left: 1000,
            }];
        };
        // Held by something else: no net.
        hold(&mut view);
        view.animate(0.0);
        assert!(view.looks[1].net.is_none());
        // Thrown, without a hit sound: in the hand, in flight, then on the target.
        assert!(!throw(&mut view, false).contains(&HIT_SOUND));
        assert!(view.looks[0].special);
        assert_eq!(view.looks[1].net.unwrap().flown(), None);
        assert!(
            !view
                .animate(NET_LEAVES + NET_FLIGHT / 2.0)
                .contains(&HIT_SOUND)
        );
        let net = view.looks[1].net.unwrap();
        assert!((net.flown().unwrap() - 0.5).abs() < 1e-4 && !net.landed());
        view.animate(NET_FLIGHT);
        assert!(view.looks[1].net.unwrap().landed());
        // A second net that misses leaves the first one in place.
        throw(&mut view, true);
        assert!(view.looks[1].net.unwrap().caught);
        view.arena.fighters[1].effects.clear();
        view.animate(0.0);
        assert!(view.looks[1].net.is_none(), "free");
        // One that misses flies, then is gone, even over a fighter a trap holds.
        throw(&mut view, true);
        assert!(view.looks[1].net.is_some());
        hold(&mut view);
        view.animate(1.0);
        assert!(view.looks[1].net.is_none());
        // Caught in a trap in place of the net: no net any more.
        throw(&mut view, false);
        view.arena.log.push(Event {
            tick: 0,
            kind: EventKind::Blast {
                owner: caster,
                spell: 0,
                target,
                damage: 1,
                part: None,
            },
        });
        view.animate(0.0);
        assert!(view.looks[1].net.is_none());
    }

    #[test]
    fn a_fighter_pulled_slides_to_its_place_and_is_told() {
        use lanista_core::log::Event;

        let data = DesignData::load().unwrap();
        let mut view = FightView::new(random_duel(&data, 3), Cast::default());
        let (caster, target) = (view.arena.fighters[0].id, view.arena.fighters[1].id);
        let before = view.drawn_positions()[1];
        view.arena.fighters[1].position.x -= 3.0;
        view.arena.log.push(Event {
            tick: 0,
            kind: EventKind::Pull {
                caster,
                target,
                spell: 0,
            },
        });
        assert!(!view.animate(0.0).contains(&HIT_SOUND));
        assert_eq!(view.looks[0].pose, Pose::Cast);
        let gap = |view: &FightView| before.x - view.drawn_positions()[1].x;
        assert!(gap(&view).abs() < 1e-4, "still where it was");
        view.animate(SLIDE_SECONDS / 2.0);
        assert!((gap(&view) - 1.5).abs() < 1e-4, "halfway");
        view.animate(SLIDE_SECONDS);
        assert!((gap(&view) - 3.0).abs() < 1e-4, "in place");
        assert_eq!(view.feed(1), ["combattant 0 ramène combattant 1 vers soi."]);
    }

    #[test]
    fn a_fighter_rushing_slides_to_its_place_then_strikes_unless_stopped() {
        use lanista_core::log::Event;

        let rushed = |stopped| {
            let data = DesignData::load().unwrap();
            let mut view = FightView::new(random_duel(&data, 3), Cast::default());
            let (caster, target) = (view.arena.fighters[0].id, view.arena.fighters[1].id);
            let rush = data.classes[4].spells.iter().find(|s| s.rushes.is_some());
            view.arena.fighters[0].spells[0] = rush.unwrap().clone();
            let before = view.drawn_positions()[0];
            view.arena.fighters[0].position.x += 3.0;
            let kind = EventKind::Rush {
                caster,
                target,
                spell: 0,
                stopped,
            };
            view.arena.log.push(Event { tick: 0, kind });
            if !stopped {
                let kind = EventKind::Cast {
                    caster,
                    target,
                    spell: 0,
                    damage: 5,
                    missed: false,
                    part: None,
                };
                view.arena.log.push(Event { tick: 0, kind });
            }
            view.animate(0.0);
            assert_eq!(view.looks[0].pose, Pose::Cast);
            assert!(view.looks[0].special, "the rush's own images");
            let gap = |view: &FightView| view.drawn_positions()[0].x - before.x;
            assert!(gap(&view).abs() < 1e-4, "still where it was");
            let sounds = view.animate(SLIDE_SECONDS);
            assert!((gap(&view) - 3.0).abs() < 1e-4, "in place");
            assert_eq!(sounds.contains(&HIT_SOUND), !stopped);
            view.feed(2)
        };
        assert_eq!(rushed(false)[0], "combattant 0 se rue sur combattant 1.");
        assert_eq!(
            rushed(true).last().unwrap(),
            "combattant 0 se rue sur combattant 1, sans arriver jusque-là."
        );
    }

    #[test]
    fn a_fighter_that_lost_a_limb_and_died_is_told_dead() {
        let data = DesignData::load().unwrap();
        let mut arena = random_duel(&data, 65);
        arena.fighters[1].severed = Some(Location::Arm(lanista_core::fighter::injury::Side::Left));
        arena.fighters[1].hp = 0;
        let view = FightView::new(arena, Cast::default());
        assert_eq!(view.way_out(&view.arena.fighters[1]), Some(WayOut::Dead));
    }

    #[test]
    fn a_fighter_is_found_under_the_pointer_and_named() {
        let data = DesignData::load().unwrap();
        let arena = random_duel(&data, 42);
        let first = arena.fighters[0].position;
        let cast = Cast {
            names: vec!["Gladiateur n° 1".into()],
            ..Cast::default()
        };
        let view = FightView::new(arena, cast);
        let on = vec2(to_f32(first.x) + 0.3, to_f32(first.y) - 0.3);
        assert_eq!(view.fighter_at(on), Some(FighterId(0)));
        assert_eq!(view.fighter_at(vec2(-5.0, -5.0)), None);
        assert_eq!(view.name(FighterId(0)), "Gladiateur n° 1");
        assert_eq!(view.name(FighterId(1)), "combattant 1");
        assert_eq!(view.world(), Rect::new(-1.0, -1.0, 22.0, 22.0));
        assert_eq!(view.framed(), Rect::new(-1.0, -2.0, 22.0, 23.0));
    }

    #[test]
    fn the_living_are_drawn_over_the_dead_and_from_back_to_front() {
        let data = DesignData::load().unwrap();
        let mut view = FightView::new(random_duel(&data, 42), Cast::default());
        assert_eq!(view.drawn_order(&[vec2(4.0, 5.0), vec2(4.0, 5.5)]), [0, 1]);
        assert_eq!(view.drawn_order(&[vec2(4.0, 5.5), vec2(4.0, 5.0)]), [1, 0]);
        view.arena.fighters[0].hp = 0;
        assert_eq!(view.drawn_order(&[vec2(4.0, 5.5), vec2(4.0, 5.0)]), [0, 1]);
    }
}
