//! Debug builds only: the design data reloaded when a `data/` file changes, and a
//! console to give money, skip weeks or force a fight.

use std::time::{Duration, Instant, SystemTime};

use reesch::egui;

/// Whether the debug tools are on: in a debug build.
pub const ON: bool = cfg!(debug_assertions);

/// Watches the newest change among the `data/` files, read at most once a second.
pub struct DataWatch {
    newest: Option<SystemTime>,
    checked: Instant,
}

impl Default for DataWatch {
    fn default() -> Self {
        Self {
            newest: newest_change(),
            checked: Instant::now(),
        }
    }
}

impl DataWatch {
    /// Whether a `data/` file changed since the last call that said so.
    pub fn changed(&mut self) -> bool {
        if self.checked.elapsed() < Duration::from_secs(1) {
            return false;
        }
        self.checked = Instant::now();
        let newest = newest_change();
        let changed = newest > self.newest;
        self.newest = newest;
        changed
    }
}

/// When the last-changed file of `data/`, or of its folders, was written.
fn newest_change() -> Option<SystemTime> {
    let mut newest = None;
    let mut folders = vec![std::path::PathBuf::from("data")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                folders.push(entry.path());
            } else {
                newest = newest.max(meta.modified().ok());
            }
        }
    }
    newest
}

/// A command typed in the console.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Adds this money to the club, below 0 to take it.
    Money(i64),
    /// Plays this many weeks with the suggested decisions, no fight watched.
    Weeks(u32),
    /// Sends the club's fighter at this index, or all of them, to fight this week, then
    /// plays it.
    Fight(Option<usize>),
}

pub const HELP: &str = "money <n> | weeks <n> | fight [fighter index]";

impl std::str::FromStr for Command {
    type Err = &'static str;

    fn from_str(line: &str) -> Result<Self, Self::Err> {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or_default();
        let arg = words.next();
        let command = match (name, arg) {
            ("money", Some(n)) => n.parse().map(Self::Money).ok(),
            ("weeks", Some(n)) => n.parse().map(Self::Weeks).ok(),
            ("fight", None) => Some(Self::Fight(None)),
            ("fight", Some(i)) => i.parse().map(|i| Self::Fight(Some(i))).ok(),
            _ => None,
        };
        command.filter(|_| words.next().is_none()).ok_or(HELP)
    }
}

/// The console's window, opened and closed by F2.
#[derive(Default)]
pub struct Console {
    open: bool,
    line: String,
    /// What the commands answered, the newest last.
    log: Vec<String>,
}

impl Console {
    /// Shows the window when open; returns the command typed, once Enter is pressed.
    pub fn window(&mut self, ui: &egui::Context) -> Option<Command> {
        if ui.input(|i| i.key_pressed(egui::Key::F2)) {
            self.open = !self.open;
        }
        let mut command = None;
        let mut open = self.open;
        egui::Window::new("Debug").open(&mut open).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(200.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in &self.log {
                        ui.monospace(line);
                    }
                });
            let field = ui.text_edit_singleline(&mut self.line);
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let line = std::mem::take(&mut self.line);
                self.log.push(format!("> {line}"));
                match line.parse::<Command>() {
                    Ok(c) => command = Some(c),
                    Err(help) => self.log.push(help.to_owned()),
                }
                field.request_focus();
            }
        });
        self.open = open;
        command
    }

    /// Writes `line` under the commands.
    pub fn answer(&mut self, line: String) {
        self.log.push(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_read_and_anything_else_refused() {
        assert_eq!("money -500".parse(), Ok(Command::Money(-500)));
        assert_eq!("weeks 10".parse(), Ok(Command::Weeks(10)));
        assert_eq!(" fight ".parse(), Ok(Command::Fight(None)));
        assert_eq!("fight 2".parse(), Ok(Command::Fight(Some(2))));
        for wrong in ["", "money", "weeks -1", "fight x", "money 5 6", "jump"] {
            assert_eq!(wrong.parse::<Command>(), Err(HELP), "{wrong}");
        }
    }
}
