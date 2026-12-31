//! The week's fights: what to watch, and their cards in the summary, the two fighters face to
//! face.

use lanista_core::colosseum::ColosseumId;
use lanista_core::design_data::DesignData;
use lanista_core::fighter::FighterId;
use lanista_core::fighter::career::CareerFighter;
use lanista_core::fighter::fame::FightResult;
use lanista_core::fighter::injury::Injury;
use lanista_core::journal::FightLine;
use lanista_core::state::GameState;
use macroquad::prelude::*;
use reesch::egui;

use super::FightReport;
use super::widgets::{chip, fraction};
use crate::arena_scene::Setting;
use crate::combat_screen::Watched;
use crate::fight_view::{Cast, Intro};
use crate::lang::tr;
use crate::texts::{
    against_text, change, class_name, colosseum_name, fighter_name, injury_text, loadout_name,
    result_text, stage_name,
};
use crate::theme::{self, Icon};

/// The week's fights to watch, in club order, each once, though several of the club's
/// fighters shared a melee: the fight before its first tick, the club's fighters named
/// and ringed, the others by name and class, everyone's Elo there, and those who fall
/// at 0 HP but survive the fatal blow.
pub(super) fn to_watch(
    fights: &[FightReport],
    state: &GameState,
    data: &DesignData,
) -> Vec<Watched> {
    let mut seeds = Vec::new();
    let mut watched = Vec::new();
    for report in fights {
        let fight = &report.fight;
        if seeds.contains(&fight.seed) {
            continue;
        }
        seeds.push(fight.seed);
        let mine: Vec<&FightReport> = fights
            .iter()
            .filter(|f| f.fight.seed == fight.seed)
            .collect();
        let names = (0..fight.setup.fighters.len())
            .map(|k| {
                let id = FighterId(u32::try_from(k).unwrap_or(u32::MAX));
                if let Some(club) = mine.iter().find(|f| f.fight.me == id) {
                    let i = club.fighter;
                    return state
                        .fighters
                        .get(i)
                        .map_or_else(|| "?".into(), |f| fighter_name(i, f, data));
                }
                fight
                    .setup
                    .fighters
                    .get(k)
                    .map_or_else(|| "?".into(), |o| outsider_name(o, data))
            })
            .collect();
        let elos = fight
            .setup
            .fighters
            .iter()
            .map(|f| elo_in(state, report.colosseum, f))
            .collect();
        let intros = fight
            .setup
            .fighters
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let class = class_name(f, data);
                Intro {
                    name: if f.name.is_empty() {
                        class.clone()
                    } else {
                        stage_name(&f.name)
                    },
                    class,
                    loadout: loadout_name(f, f.loadout, data),
                    season: f.season_record,
                    career: f.record,
                    no_armour: fight
                        .setup
                        .entrants
                        .get(k)
                        .is_some_and(|e| e.refused.armour),
                }
            })
            .collect();
        let survivors = (0..)
            .zip(fight.survived_fatal_blow.iter().copied())
            .filter(|&(_, survived)| survived)
            .map(|(id, _)| FighterId(id))
            .collect();
        watched.push(Watched {
            arena: fight.start(data),
            cast: Cast {
                names,
                club: mine.iter().map(|f| f.fight.me).collect(),
                survivors,
                elos,
                intros,
                setting: usize::try_from(report.colosseum.0)
                    .ok()
                    .and_then(|i| data.world.colosseums.get(i))
                    .map_or_else(Setting::default, |c| Setting::new(c, report.title)),
            },
        });
    }
    watched
}

/// "Flamma (Chasseur)": a fighter of a fight not of the club, as it went in; by its class
/// if it has no name.
fn outsider_name(fighter: &CareerFighter, data: &DesignData) -> String {
    let class = class_name(fighter, data);
    if fighter.name.is_empty() {
        class
    } else {
        tr!(
            "fighter-name",
            name = stage_name(&fighter.name),
            class = class
        )
    }
}

/// `fighter`'s Elo in `colosseum` now, found by its number among those ranked there;
/// `None` if unranked.
fn elo_in(state: &GameState, colosseum: ColosseumId, fighter: &CareerFighter) -> Option<i32> {
    let rosters = state.rosters();
    state
        .colosseums
        .get(usize::try_from(colosseum.0).ok()?)?
        .ranking
        .iter()
        .find(|r| {
            rosters
                .fighter(r.contender)
                .is_some_and(|f| f.id == fighter.id)
        })
        .map(|r| r.elo)
}

/// One fight of the summary in a frame: who fought where and how it ended, the two
/// sides face to face stat by stat, then what it brought the club; returns whether
/// « Revoir le combat » was clicked.
pub(super) fn fight_card(
    ui: &mut egui::Ui,
    report: &FightReport,
    state: &GameState,
    data: &DesignData,
) -> bool {
    let fight = &report.fight;
    let fighter = &state.fighters[report.fighter];
    let mut again = false;
    egui::Frame::group(ui.style())
        .fill(ui.visuals().extreme_bg_color)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let name = fighter_name(report.fighter, fighter, data);
                ui.label(egui::RichText::new(name).strong().color(theme::BRONZE));
                let place = colosseum_name(report.colosseum, data);
                ui.label(egui::RichText::new(tr!("summary-at", place = place)).weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    chip(ui, result_icon(&report.line), result_text(&report.line));
                });
            });
            ui.horizontal(|ui| {
                ui.label(against_text(&report.line, data));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let seconds = fight.ticks / lanista_core::combat::TICKS_PER_SECOND;
                    ui.label(egui::RichText::new(tr!("summary-time", seconds = seconds)).weak())
                        .on_hover_text(tr!("summary-seed", seed = fight.seed.to_string()));
                });
            });
            ui.add_space(4.0);
            face_to_face(ui, report, state, data);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let money = format!("{:+}", report.money);
                chip(
                    ui,
                    signed_icon(report.money, Icon::Money),
                    tr!("summary-money-chip", money = money),
                );
                let fame = format!("{:+}", fight.fame_change);
                let fame_icon = signed_icon(i64::from(fight.fame_change), Icon::Fame);
                chip(ui, fame_icon, tr!("summary-fame-chip", fame = fame));
                let (before, after) = report.form;
                let form_change = i64::from(after) - i64::from(before);
                let form = change(&tr!("roster-form"), before, after);
                chip(ui, signed_icon(form_change, Icon::Fit), form);
                if let Some(injury) = report.injury {
                    let text = injury_text(injury, fighter.dominant_hand);
                    chip(ui, injury_icon(injury), text);
                }
            });
            ui.add_space(2.0);
            again = ui.button(tr!("summary-watch-again")).clicked();
        });
    again
}

/// A fight's sides stat by stat. A duel puts the club's fighter on the left and its
/// opponent on the right, a bar each growing out from the stat's name, the longer one
/// the bigger value; a melee shows the club's fighter alone.
fn face_to_face(ui: &mut egui::Ui, report: &FightReport, state: &GameState, data: &DesignData) {
    let fight = &report.fight;
    let names = [
        tr!("summary-damage-dealt"),
        tr!("summary-damage-taken"),
        tr!("summary-spells-cast"),
        tr!("summary-misses"),
        tr!("summary-stuns"),
        tr!("summary-hp-left"),
    ];
    let values = |f: &lanista_core::log::FighterReport| {
        [
            f.damage_dealt,
            f.damage_taken,
            f.spells_cast,
            f.misses,
            f.stuns,
            f.hp,
        ]
    };
    let opponent = fight.opponent().filter(|_| !fight.is_melee());
    let sides: Vec<[u32; 6]> = if opponent.is_some() {
        fight.report.fighters.iter().map(values).collect()
    } else {
        fight.mine().into_iter().map(values).collect()
    };
    let plain = ui.visuals().widgets.active.bg_fill;
    let [mine, theirs] = sides.as_slice() else {
        egui::Grid::new(("face_to_face", fight.seed, report.fighter)).show(ui, |ui| {
            for (row, name) in names.into_iter().enumerate() {
                ui.label(egui::RichText::new(name).small());
                ui.label(sides.first().map_or(0, |mine| mine[row]).to_string());
                ui.end_row();
            }
        });
        return;
    };
    let them = opponent.map_or_else(String::new, |o| {
        let name = outsider_name(o, data);
        elo_in(state, report.colosseum, o).map_or_else(
            || name.clone(),
            |elo| tr!("fighter-elo", name = name.as_str(), elo = elo),
        )
    });
    face_row(
        ui,
        |ui| {
            ui.label(
                egui::RichText::new(tr!("summary-yours"))
                    .small()
                    .color(theme::BRONZE),
            );
        },
        "",
        |ui| {
            ui.label(
                egui::RichText::new(tr!("summary-opponent", them = them))
                    .small()
                    .weak(),
            );
        },
    );
    for (row, name) in names.iter().enumerate() {
        let max = mine[row].max(theirs[row]);
        face_row(
            ui,
            |ui| {
                ui.label(mine[row].to_string());
                half_bar(ui, mine[row], max, theme::BRONZE, true);
            },
            name,
            |ui| {
                half_bar(ui, theirs[row], max, plain, false);
                ui.label(theirs[row].to_string());
            },
        );
    }
}

/// Width of a side of the face to face: its bar and its value.
const SIDE_WIDTH: f32 = HALF_BAR_WIDTH + 50.0;
/// Width of the stat's name between the two sides, room for « Dégâts infligés ».
const STAT_NAME_WIDTH: f32 = 130.0;

/// One line of the face to face: the club's side right-aligned, the stat's `name`
/// centred on one line, the opponent's side left-aligned, each its fixed width.
pub(super) fn face_row(
    ui: &mut egui::Ui,
    left: impl FnOnce(&mut egui::Ui),
    name: &str,
    right: impl FnOnce(&mut egui::Ui),
) {
    let height = ui.spacing().interact_size.y * 0.75;
    ui.horizontal(|ui| {
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(egui::vec2(SIDE_WIDTH, height), layout, left);
        let centred = egui::Layout::centered_and_justified(egui::Direction::LeftToRight);
        ui.allocate_ui_with_layout(egui::vec2(STAT_NAME_WIDTH, height), centred, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(name).small()).extend());
        });
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(egui::vec2(SIDE_WIDTH, height), layout, right);
    });
}

/// Width of one side's bar in the fight summary.
const HALF_BAR_WIDTH: f32 = 90.0;

/// A thin bar filled to `value` out of `max`, from its right end if `leftward`.
pub(super) fn half_bar(
    ui: &mut egui::Ui,
    value: u32,
    max: u32,
    color: egui::Color32,
    leftward: bool,
) {
    let size = egui::vec2(HALF_BAR_WIDTH, 10.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let width = rect.width() * fraction(value, max);
    let filled = if leftward {
        egui::Rect::from_min_max(egui::pos2(rect.right() - width, rect.top()), rect.max)
    } else {
        egui::Rect::from_min_size(rect.min, egui::vec2(width, rect.height()))
    };
    ui.painter().rect_filled(filled, 3.0, color);
}

/// A laurel for a win, a broken sword for a loss, a skull for a death, a white flag
/// for giving up, a balance for no winner.
fn result_icon(line: &FightLine) -> Icon {
    match line.result {
        _ if line.died => Icon::Dead,
        FightResult::Won => Icon::Win,
        FightResult::Lost => Icon::Loss,
        FightResult::GaveUp => Icon::GaveUp,
        FightResult::Unfinished => Icon::Draw,
    }
}

/// A green ▲ for a gain, a red ▼ for a loss, `same` for nothing.
fn signed_icon(change: i64, same: Icon) -> Icon {
    match change.signum() {
        1 => Icon::Up,
        -1 => Icon::Down,
        _ => same,
    }
}

/// A wound for an injury that heals, a scar for one that stays.
pub(super) fn injury_icon(injury: Injury) -> Icon {
    if injury.is_permanent() {
        Icon::Scar
    } else {
        Icon::Wound
    }
}
