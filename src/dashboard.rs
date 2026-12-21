// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The dashboard, which the installer opens after the first run: a table with a row for this computer and one for each
//! machine kept ([`crate::state::Saved::machines`]), and a column for each of Gasho's programs and Claude Code. A cell
//! says the version in, offers to put it in (「インストール」, 「ログインする」), or says it does not go on that machine
//! (「—」). Each row is read on its own ([`Job::Read`], [`crate::status`]) and read again once work on it ends, so a
//! machine that cannot be read, or whose work failed, says so on its own row and leaves the others as they are.

use crate::flow::{self, Line, RowId, Tone, Work};
use crate::hosts::{AddError, Destination};
use crate::status::Status;
use crate::system::{Os, System};

/// Why a program that registers with gasho-hub cannot go in: no machine of the table has gasho-hub.
pub const NO_HUB: &str = "Hub のあるマシンが表にありません。先に「マシンを足す」で足してください";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Column {
    Hub,
    Daemon,
    /// Gasho.GPUI.
    Desktop,
    Senju,
    Claude,
}

impl Column {
    pub const ALL: [Column; 5] = [
        Column::Hub,
        Column::Daemon,
        Column::Desktop,
        Column::Senju,
        Column::Claude,
    ];

    /// From 0.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Its name in the table's head.
    pub fn label(self) -> &'static str {
        match self {
            Column::Hub => "Hub",
            Column::Daemon => "Daemon",
            Column::Desktop => "Desktop アプリ",
            Column::Senju => "Senju",
            Column::Claude => "Claude Code",
        }
    }

    /// The program, under its name.
    pub fn program(self) -> &'static str {
        match self {
            Column::Hub => "gasho-hub",
            Column::Daemon => "gasho-daemon",
            Column::Desktop => "Gasho.GPUI",
            Column::Senju => "gasho-senju",
            Column::Claude => "claude",
        }
    }
}

/// What a cell shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    /// In: its version, or 「ログイン済み」 for Claude Code.
    Installed(String),
    /// 「インストール」.
    Install,
    /// 「ログインする」: Claude Code is in, and no one is logged in to it.
    Login,
    /// Work going on, not pressed: 「インストール中」, 「登録中」.
    Busy(&'static str),
    /// 「—」: it does not go on this machine.
    Unavailable,
}

/// A row of the table, as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: RowId,
    pub name: String,
    /// `user@host`, or nothing when it is the name.
    pub address: String,
    pub here: bool,
    /// `Ubuntu 24.04 · x86_64`; `None` while it is read for the first time (「接続中」).
    pub system: Option<String>,
    /// In the order of [`Column::ALL`].
    pub cells: [Cell; 5],
    pub lines: Vec<Line>,
}

/// A piece of work a press (or another job's end) starts. `destination` is the machine's, `None` for this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// Reads what is on the machine.
    Read {
        row: RowId,
        destination: Option<Destination>,
    },
    /// 「インストール」: `hub` is the machine gasho-hub is on, which Gasho.GPUI and Senju register with.
    Install {
        row: RowId,
        column: Column,
        destination: Option<Destination>,
        hub: Option<Destination>,
    },
    /// Registers the machine's gasho-daemon with a code of `gasho-hub pair`.
    Register {
        row: RowId,
        destination: Option<Destination>,
        hub: Destination,
    },
}

/// How a job ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Read(Result<Status, String>),
    /// With what the machine said to look at, or why it failed.
    Finished(Result<Vec<String>, String>),
}

/// A row and what is known of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Machine {
    /// `None` for this computer.
    destination: Option<Destination>,
    /// What the last read that worked said.
    status: Option<Status>,
    reading: bool,
    /// Why the last read failed.
    unread: Option<String>,
    /// The work of each column, in the order of [`Column::ALL`].
    work: [Work; 5],
    register: Work,
    /// 「ログインする」 opened a terminal: the row is read again when the window comes back to the front.
    logging_in: bool,
}

impl Machine {
    fn new(destination: Option<Destination>) -> Machine {
        Machine {
            destination,
            status: None,
            reading: false,
            unread: None,
            work: Default::default(),
            register: Work::Idle,
            logging_in: false,
        }
    }

    fn here(&self) -> bool {
        self.destination.is_none()
    }

    /// What `column` shows of the machine whose `status` was read.
    fn cell(&self, column: Column, status: &Status) -> Cell {
        if self.work[column.index()] == Work::Running {
            return Cell::Busy("インストール中");
        }
        if column == Column::Daemon && self.register == Work::Running {
            return Cell::Busy("登録中");
        }
        let system = &status.system;
        let made_for = system.platform().is_some();
        let put = |version: &Option<String>| match version {
            Some(version) if version.is_empty() => Cell::Installed("インストール済み".to_owned()),
            Some(version) => Cell::Installed(version.clone()),
            None => Cell::Install,
        };
        match column {
            Column::Hub => match &status.hub {
                Some(version) => Cell::Installed(version.clone()),
                None => Cell::Unavailable,
            },
            Column::Daemon if system.os == Os::Windows || !made_for => Cell::Unavailable,
            // A registration that failed is tried again by installing again.
            Column::Daemon if matches!(self.register, Work::Failed(_)) => Cell::Install,
            Column::Daemon => put(&status.daemon),
            Column::Desktop if !self.here() || !made_for => Cell::Unavailable,
            Column::Desktop => put(&status.gpui),
            Column::Senju if !self.here() && system.os == Os::Windows => Cell::Unavailable,
            Column::Senju if !system.desktop || !made_for => Cell::Unavailable,
            Column::Senju => put(&status.senju),
            Column::Claude if status.daemon.is_none() => Cell::Unavailable,
            Column::Claude => match &status.claude {
                None => Cell::Install,
                Some(claude) if claude.logged_in => Cell::Installed("ログイン済み".to_owned()),
                Some(_) => Cell::Login,
            },
        }
    }

    fn cells(&self) -> [Cell; 5] {
        Column::ALL.map(|column| match &self.status {
            Some(status) => self.cell(column, status),
            None => Cell::Unavailable,
        })
    }

    fn lines(&self) -> Vec<Line> {
        let mut lines = Vec::new();
        if let Some(why) = &self.unread {
            lines.push(Line::new(Tone::Error, format!("読めませんでした: {why}")));
        }
        for column in Column::ALL {
            match &self.work[column.index()] {
                Work::Done(notes) => {
                    lines.extend(notes.iter().map(|note| Line::new(Tone::Warning, note.clone())));
                    let on_mac = self.status.as_ref().is_some_and(|status| status.system.os == Os::Mac);
                    if column == Column::Senju && on_mac {
                        let name = self
                            .destination
                            .as_ref()
                            .map_or("このコンピューター", |d| d.name.as_str());
                        lines.push(flow::mac_permissions(name));
                    }
                }
                Work::Failed(why) => lines.push(Line::new(
                    Tone::Error,
                    format!("{} を入れられませんでした: {why}", column.label()),
                )),
                Work::Idle | Work::Running => {}
            }
        }
        match &self.register {
            Work::Idle => {}
            Work::Running => lines.push(Line::new(Tone::Muted, "Gasho サーバーに登録しています")),
            Work::Done(_) => lines.push(Line::new(Tone::Success, "Gasho サーバーに登録しました")),
            Work::Failed(why) => lines.push(Line::new(
                Tone::Error,
                format!("Gasho サーバーに登録できませんでした: {why}"),
            )),
        }
        lines
    }
}

/// The rows of a table with `machines` machines: this computer's first.
fn ids(machines: usize) -> impl Iterator<Item = RowId> {
    std::iter::once(RowId::Here).chain((0..machines).map(RowId::Machine))
}

/// The table's rows and what is on each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dashboard {
    /// This computer.
    pub here: System,
    this: Machine,
    machines: Vec<Machine>,
    /// The machine gasho-hub is on, as kept.
    kept_hub: Option<String>,
}

impl Dashboard {
    /// The table of this computer, whose system is `here`, before any machine is added; `hub` is the machine kept as
    /// gasho-hub's.
    pub fn new(here: System, hub: Option<String>) -> Dashboard {
        Dashboard {
            here,
            this: Machine::new(None),
            machines: Vec::new(),
            kept_hub: hub,
        }
    }

    /// Adds a machine, unless one has its name: its row either way. It is read with [`Dashboard::read`].
    pub fn add(&mut self, destination: Destination) -> RowId {
        if let Some(at) = self
            .machines
            .iter()
            .position(|m| m.destination.as_ref().is_some_and(|d| d.name == destination.name))
        {
            return RowId::Machine(at);
        }
        self.machines.push(Machine::new(Some(destination)));
        RowId::Machine(self.machines.len() - 1)
    }

    /// The machines' names, as ssh is given them: what [`crate::state::Saved::machines`] keeps.
    pub fn names(&self) -> Vec<String> {
        self.machines
            .iter()
            .filter_map(|m| m.destination.as_ref().map(|d| d.name.clone()))
            .collect()
    }

    fn machine(&self, row: RowId) -> Option<&Machine> {
        match row {
            RowId::Here => Some(&self.this),
            RowId::Machine(at) => self.machines.get(at),
        }
    }

    fn machine_mut(&mut self, row: RowId) -> Option<&mut Machine> {
        match row {
            RowId::Here => Some(&mut self.this),
            RowId::Machine(at) => self.machines.get_mut(at),
        }
    }

    /// The machine gasho-hub is on: the one kept, else the first read with gasho-hub on it.
    pub fn hub(&self) -> Option<&Destination> {
        let destinations = || self.machines.iter().filter_map(|m| m.destination.as_ref());
        let kept = self
            .kept_hub
            .as_ref()
            .and_then(|kept| destinations().find(|d| &d.name == kept));
        kept.or_else(|| {
            self.machines
                .iter()
                .find(|m| m.status.as_ref().is_some_and(|status| status.hub.is_some()))
                .and_then(|m| m.destination.as_ref())
        })
    }

    /// Reads `row` again, unless it is being read.
    pub fn read(&mut self, row: RowId) -> Option<Job> {
        let m = self.machine_mut(row)?;
        if m.reading {
            return None;
        }
        m.reading = true;
        Some(Job::Read {
            row,
            destination: m.destination.clone(),
        })
    }

    /// Reads every row.
    pub fn read_all(&mut self) -> Vec<Job> {
        ids(self.machines.len()).filter_map(|row| self.read(row)).collect()
    }

    /// Reads again the rows where 「ログインする」 opened a terminal: the window is in front again.
    pub fn read_logging_in(&mut self) -> Vec<Job> {
        let waiting: Vec<RowId> = ids(self.machines.len())
            .filter(|&row| self.machine(row).is_some_and(|m| m.logging_in))
            .collect();
        waiting.into_iter().filter_map(|row| self.read(row)).collect()
    }

    pub fn rows(&self) -> Vec<Row> {
        ids(self.machines.len())
            .filter_map(|id| Some(self.row(id, self.machine(id)?)))
            .collect()
    }

    fn row(&self, id: RowId, m: &Machine) -> Row {
        let (name, address) = match &m.destination {
            None => ("このコンピューター".to_owned(), String::new()),
            Some(d) => {
                let address = d.address();
                let address = if address == d.name { String::new() } else { address };
                (d.name.clone(), address)
            }
        };
        let system = match (&m.status, m.here()) {
            (_, true) => Some(self.here.label()),
            (Some(status), false) => Some(status.system.label()),
            (None, false) if m.unread.is_some() => Some("未接続".to_owned()),
            (None, false) => None,
        };
        Row {
            id,
            name,
            address,
            here: m.here(),
            system,
            cells: m.cells(),
            lines: m.lines(),
        }
    }

    /// 「インストール」 of `column` on `row`: the job to run, if the cell has that button.
    pub fn press(&mut self, row: RowId, column: Column) -> Option<Job> {
        let hub = self.hub().cloned();
        let m = self.machine_mut(row)?;
        if m.cells()[column.index()] != Cell::Install {
            return None;
        }
        m.work[column.index()] = Work::Running;
        if column == Column::Daemon {
            m.register = Work::Idle;
        }
        Some(Job::Install {
            row,
            column,
            destination: m.destination.clone(),
            hub,
        })
    }

    /// 「ログインする」 on `row`: the machine's name (`None` for this computer) and where Claude Code is on it, for the
    /// terminal to run.
    pub fn login(&mut self, row: RowId) -> Option<(Option<String>, String)> {
        let m = self.machine_mut(row)?;
        if m.cells()[Column::Claude.index()] != Cell::Login {
            return None;
        }
        let path = m.status.as_ref()?.claude.as_ref()?.path.clone();
        m.logging_in = true;
        Some((m.destination.as_ref().map(|d| d.name.clone()), path))
    }

    /// How `job` ended. Returns the jobs its end starts: the registration of a gasho-daemon put in, and a read of the
    /// row once its work is done.
    pub fn finished(&mut self, job: &Job, ended: Ended) -> Vec<Job> {
        let hub = self.hub().cloned();
        let row = match (job, ended) {
            (Job::Read { row, .. }, Ended::Read(result)) => {
                if let Some(m) = self.machine_mut(*row) {
                    m.reading = false;
                    match result {
                        Ok(status) => {
                            let logged_in = status.claude.as_ref().is_some_and(|claude| claude.logged_in);
                            m.logging_in &= !logged_in;
                            m.status = Some(status);
                            m.unread = None;
                        }
                        Err(why) => m.unread = Some(why),
                    }
                }
                return Vec::new();
            }
            (Job::Install { row, column, .. }, Ended::Finished(result)) => {
                let Some(m) = self.machine_mut(*row) else {
                    return Vec::new();
                };
                let done = result.is_ok();
                m.work[column.index()] = match result {
                    Ok(notes) => Work::Done(notes),
                    Err(why) => Work::Failed(why),
                };
                if !done {
                    return Vec::new();
                }
                if *column == Column::Daemon {
                    let Some(hub) = hub else {
                        m.register = Work::Failed(NO_HUB.to_owned());
                        return self.read(*row).into_iter().collect();
                    };
                    m.register = Work::Running;
                    return vec![Job::Register {
                        row: *row,
                        destination: m.destination.clone(),
                        hub,
                    }];
                }
                *row
            }
            (Job::Register { row, .. }, Ended::Finished(result)) => {
                if let Some(m) = self.machine_mut(*row) {
                    m.register = match result {
                        Ok(notes) => Work::Done(notes),
                        Err(why) => Work::Failed(why),
                    };
                }
                *row
            }
            _ => return Vec::new(),
        };
        self.read(row).into_iter().collect()
    }
}

/// What 「マシンを足す」 says of a destination it does not add.
pub fn add_error(error: &AddError) -> String {
    match error {
        AddError::Unknown(destination) => format!(
            "{destination} は初めて接続するマシンなので、足せません。先に端末で ssh {destination} を流して、\
             一度接続してから足してください。"
        ),
        other => other.to_string(),
    }
}
