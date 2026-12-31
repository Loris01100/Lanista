//! The club's newspaper, the Acta Diurna: its issues, its masthead and its articles on
//! parchment.

use lanista_core::state::WorldNews;
use macroquad::prelude::*;
use reesch::egui;

use super::{ClubScreen, PAPER_COLUMNS_FROM, PAPER_WIDTH};
use crate::lang::tr;
use crate::texts::{Article, date_text, world_article, year_text};
use crate::theme::{self};

impl ClubScreen {
    /// The weeks with an issue of the newspaper, newest first: the last week played, then
    /// each past week with news.
    pub(super) fn issues(&self) -> Vec<u64> {
        let played = self.last_week.as_ref().map(|(week, _)| *week);
        let past = self.news_pages().into_iter().map(|(week, _)| week);
        played
            .into_iter()
            .chain(past.filter(|&week| Some(week) != played))
            .collect()
    }

    /// The club's newspaper, the Acta Diurna, one issue at a time on a page of
    /// parchment, « Numéro précédent » and « Numéro suivant » above it. The last
    /// issue tells the club's week, the week's title fights and the world's other news;
    /// a past one, the world's news of its week.
    pub(super) fn paper(&mut self, ui: &mut egui::Ui) {
        let issues = self.issues();
        let shown = self
            .shown_issue
            .and_then(|week| issues.iter().position(|&w| w == week))
            .unwrap_or(0);
        ui.horizontal(|ui| {
            let older = shown + 1 < issues.len();
            if ui
                .add_enabled(older, egui::Button::new(tr!("paper-older")))
                .clicked()
            {
                self.shown_issue = issues.get(shown + 1).copied();
            }
            if ui
                .add_enabled(shown > 0, egui::Button::new(tr!("paper-newer")))
                .clicked()
            {
                self.shown_issue = issues.get(shown - 1).copied();
            }
            if shown > 0 && ui.button(tr!("paper-latest")).clicked() {
                self.shown_issue = None;
            }
        });
        let week = issues.get(shown).copied();
        let latest = shown == 0 && self.last_week.is_some();
        egui::ScrollArea::vertical().show(ui, |ui| {
            parchment(ui, |ui| {
                self.masthead(ui, week);
                match week {
                    None => {
                        ui.label(egui::RichText::new(tr!("paper-no-issue")).italics());
                    }
                    Some(_) if latest => self.last_issue(ui),
                    Some(week) => {
                        let pages = self.news_pages();
                        let articles = pages.iter().find(|(w, _)| *w == week);
                        paper_section(ui, &tr!("paper-world"));
                        for article in articles.into_iter().flat_map(|(_, a)| a) {
                            article_view(ui, article, true);
                        }
                    }
                }
            });
        });
    }

    /// The newspaper's name, then the issue's date and year between two rules.
    fn masthead(&self, ui: &mut egui::Ui, week: Option<u64>) {
        ui.vertical_centered(|ui| {
            let name = egui::RichText::new(tr!("paper-name").to_uppercase())
                .size(44.0)
                .strong()
                .extra_letter_spacing(6.0);
            ui.label(name);
            let issue = week.map_or_else(
                || tr!("paper-first-issue"),
                |week| {
                    tr!(
                        "paper-issue",
                        date = date_text(week, &self.data),
                        year = year_text(week, &self.data)
                    )
                },
            );
            ui.separator();
            ui.label(egui::RichText::new(issue).italics());
            ui.separator();
        });
    }

    /// The last issue: the club's week beside the week's title fights and the world's
    /// other news, in two columns on a wide enough page.
    fn last_issue(&self, ui: &mut egui::Ui) {
        let club = |ui: &mut egui::Ui| {
            paper_section(ui, &tr!("paper-club"));
            for line in self.last_week.iter().flat_map(|(_, lines)| lines) {
                ui.label(line);
            }
        };
        let world = |ui: &mut egui::Ui| {
            let (changed, defended): (Vec<_>, Vec<_>) =
                self.week_titles.iter().partition(|(changed, _)| *changed);
            if !self.week_titles.is_empty() {
                paper_section(ui, &tr!("paper-titles"));
                for (_, article) in changed {
                    article_view(ui, article, true);
                }
                if !defended.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(tr!("paper-defended")).italics());
                    for (_, article) in defended {
                        article_view(ui, article, false);
                    }
                }
            }
            let played = self.last_week.as_ref().map(|(week, _)| *week);
            let pages = self.news_pages();
            if let Some((_, articles)) = pages.iter().find(|(week, _)| Some(*week) == played) {
                paper_section(ui, &tr!("paper-world"));
                for article in articles {
                    article_view(ui, article, true);
                }
            }
        };
        if ui.available_width() >= PAPER_COLUMNS_FROM {
            ui.columns(2, |columns| {
                club(&mut columns[0]);
                world(&mut columns[1]);
            });
        } else {
            club(ui);
            world(ui);
        }
    }

    /// The world's news grouped by week, newest first; the last week played leaves out
    /// its titles, which the week's title fights tell.
    pub(super) fn news_pages(&self) -> Vec<(u64, Vec<Article>)> {
        let played = self.last_week.as_ref().map(|(week, _)| *week);
        let mut pages: Vec<(u64, Vec<Article>)> = Vec::new();
        for &news in self.state.news.iter().rev() {
            if Some(news.week) == played && matches!(news.what, WorldNews::Title(..)) {
                continue;
            }
            let article = world_article(news, &self.state, &self.data);
            match pages.last_mut() {
                Some((week, articles)) if *week == news.week => articles.push(article),
                _ => pages.push((news.week, vec![article])),
            }
        }
        pages
    }
}

/// A page of the newspaper: dark ink on parchment in a bronze frame, centred, no wider
/// than `PAPER_WIDTH`.
pub(super) fn parchment(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    // Inside the frame's own border.
    let margin = 16;
    let width =
        ui.available_width().min(PAPER_WIDTH) - 2.0 * (f32::from(margin) + theme::FRAME_BORDER);
    ui.vertical_centered(|ui| {
        theme::Frame::Parchment.show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::same(margin))
                .show(ui, |ui| {
                    ui.set_width(width);
                    let visuals = ui.visuals_mut();
                    visuals.override_text_color = Some(theme::INK);
                    // `RichText::strong` takes this one, over the colour above.
                    visuals.widgets.active.fg_stroke.color = theme::INK;
                    visuals.widgets.noninteractive.bg_stroke.color = theme::INK;
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), add);
                });
        });
    });
}

/// A section of the newspaper: its name in red ink, in capitals, over a rule.
fn paper_section(ui: &mut egui::Ui, name: &str) {
    ui.add_space(10.0);
    let name = egui::RichText::new(name.to_uppercase())
        .strong()
        .extra_letter_spacing(2.0)
        .color(theme::RED_INK);
    ui.label(name);
    ui.separator();
}

/// An article of the newspaper: its headline, in bold if `major`, and then who it is
/// about in small print; one about the player's club in red ink.
fn article_view(ui: &mut egui::Ui, article: &Article, major: bool) {
    let mut headline = egui::RichText::new(&article.headline);
    if major {
        headline = headline.strong();
    }
    if article.ours {
        headline = headline.color(theme::RED_INK);
    }
    ui.label(headline);
    if let (true, Some(byline)) = (major, &article.byline) {
        ui.label(egui::RichText::new(byline).small().weak());
    }
}
