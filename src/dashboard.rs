// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The dashboard, which the installer opens after the first run: a table with a row for this computer and one for each
//! machine kept ([`crate::state::Saved::machines`]), and a column for each of Gasho's programs and Claude Code. A cell
//! says the version in, offers to put it in (「インストール」, 「ログインする」), or says it does not go on that machine
//! (「—」). Each row is read on its own ([`Job::Read`], [`crate::status`]) and read again once work on it ends, so a
//! machine that cannot be read, or whose work failed, says so on its own row and leaves the others as they are.
//!
//! 「更新を調べる」 ([`Job::Check`], [`crate::update`]) reads the latest releases: a cell older than its program's says
//! the new version (「→ <版>」), and 「n つを更新する」 updates them one at a time ([`Job::Update`]), as [`Band`] says
//! above the table. The installer's own new release is in the band at the top, with 「更新する」
//! ([`Job::UpdateInstaller`]): the installer ends once that is ready, so it goes only while no work does.

use std::collections::VecDeque;

use crate::flow::{self, Line, RowId, Target, Tone, Work};
use crate::hosts::{AddError, Destination};
use crate::status::Status;
use crate::system::{Os, System};
use crate::update::{self, Latest, NewInstaller, Program, Way};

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
    /// Work going on, not pressed: 「インストール中」, 「登録中」, 「更新中」.
    Busy(&'static str),
    /// 「→ <版>」: a newer version of its program is out.
    Old(String),
    /// 「調べられません」, 「更新できません」: the row's lines say why.
    Failed(&'static str),
    /// 「—」: it does not go on this machine.
    Unavailable,
}

/// What a cell says when the latest version of one of its programs could not be read.
const UNCHECKED: &str = "調べられません";
/// What a cell says when its update failed.
const NOT_UPDATED: &str = "更新できません";

/// What is above the table once 「更新を調べる」 has read the latest releases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Band {
    /// 「<版> が出ています」 and 「`count` つを更新する」; `reopens` when Gasho.GPUI is among them, which is opened again.
    Available { text: String, count: usize, reopens: bool },
    /// 「<版> に更新しています」, `done` of `total`.
    Updating { text: String, done: usize, total: usize },
    /// How it ended: 「<版> に更新しました」, 「すべて最新の版です」, or how many could not be updated (`failed`).
    Done { text: String, failed: bool },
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
    /// 「インストール」: `hub` is where gasho-hub is, which Gasho.GPUI and Senju register with.
    Install {
        row: RowId,
        column: Column,
        destination: Option<Destination>,
        hub: Option<Target>,
    },
    /// Registers the machine's gasho-daemon with a code of `gasho-hub pair`.
    Register {
        row: RowId,
        destination: Option<Destination>,
        hub: Target,
    },
    /// 「更新を調べる」: reads the latest releases.
    Check,
    /// Updates the programs of `column` on the machine to the versions `to`, in order.
    Update {
        row: RowId,
        column: Column,
        destination: Option<Destination>,
        to: Vec<(Program, String)>,
    },
    /// 「更新する」 of the installer: makes its release `version` ready to go in once it ends.
    UpdateInstaller { version: String },
}

/// How a job ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Read(Result<Status, String>),
    /// With what the machine said to look at, or why it failed.
    Finished(Result<Vec<String>, String>),
    Checked(Latest),
}

/// The programs of `column` that are in, with their versions.
fn programs(column: Column, status: &Status) -> Vec<(Program, &str)> {
    let of = match column {
        Column::Hub => vec![(Program::Hub, &status.hub)],
        Column::Daemon => vec![(Program::Daemon, &status.daemon)],
        Column::Desktop => vec![(Program::Gpui, &status.gpui)],
        Column::Senju => vec![(Program::Senju, &status.senju)],
        Column::Claude => Vec::new(),
    };
    of.into_iter()
        .filter_map(|(program, version)| Some((program, version.as_deref()?)))
        .collect()
}

/// The programs of `column` older than their latest releases, with those releases' versions.
fn old_programs(column: Column, status: &Status, latest: &Latest) -> Vec<(Program, String)> {
    programs(column, status)
        .into_iter()
        .filter_map(|(program, version)| {
            let new = latest.of(program).as_ref().ok()?;
            update::newer(new, version).then(|| (program, new.clone()))
        })
        .collect()
}

/// What a cell whose programs are in says of the latest releases: 「調べられません」 when one could not be read, the
/// newest version of one that is older (「→ <版>」), or `None` when all are the latest.
fn against(column: Column, status: &Status, latest: &Latest) -> Option<Cell> {
    if programs(column, status)
        .iter()
        .any(|(program, _)| latest.of(*program).is_err())
    {
        return Some(Cell::Failed(UNCHECKED));
    }
    let (_, version) = old_programs(column, status, latest).into_iter().next()?;
    Some(Cell::Old(version))
}

/// The order of 「n つを更新する」: gasho-hub first, then gasho-daemon and Senju, and Gasho.GPUI, which is opened
/// again, last.
const UPDATE_ORDER: [Column; 4] = [Column::Hub, Column::Daemon, Column::Senju, Column::Desktop];

/// A cell older than its programs' latest releases.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OldCell {
    row: RowId,
    column: Column,
    /// Its programs that are older, with the versions to update them to.
    to: Vec<(Program, String)>,
}

/// 「n つを更新する」, as it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Updating {
    /// The cells still to update.
    queue: VecDeque<OldCell>,
    total: usize,
    done: usize,
    failed: usize,
    /// The versions they are updated to, for what [`Band`] says.
    versions: Vec<String>,
}

/// `version` and `rest`, or 「新しい版」 and `rest` when the versions are not all one.
fn named(versions: &[String], rest: &str) -> String {
    match versions.first() {
        Some(first) if versions.iter().all(|v| v == first) => format!("{first} {rest}"),
        _ => format!("新しい版{rest}"),
    }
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
    /// The update of each column.
    update: [Work; 5],
    register: Work,
    /// A read was asked for while one went on: the row is read again once it ends.
    again: bool,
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
            update: Default::default(),
            register: Work::Idle,
            again: false,
            logging_in: false,
        }
    }

    fn here(&self) -> bool {
        self.destination.is_none()
    }

    fn target(&self) -> Target {
        match &self.destination {
            None => Target::Here,
            Some(destination) => Target::Remote(destination.clone()),
        }
    }

    /// What `column` shows of the machine whose `status` was read, with the latest releases if they were read.
    fn cell(&self, column: Column, status: &Status, latest: Option<&Latest>) -> Cell {
        let update = &self.update[column.index()];
        match self.base(column, status) {
            Cell::Installed(_) if *update == Work::Running || (update.is_done() && self.reading) => {
                Cell::Busy("更新中")
            }
            Cell::Installed(_) if matches!(update, Work::Failed(_)) => Cell::Failed(NOT_UPDATED),
            Cell::Installed(text) if column != Column::Claude => latest
                .and_then(|latest| against(column, status, latest))
                .unwrap_or(Cell::Installed(text)),
            cell => cell,
        }
    }

    /// What `column` shows of the machine whose `status` was read, before the latest releases are.
    fn base(&self, column: Column, status: &Status) -> Cell {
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

    fn cells(&self, latest: Option<&Latest>) -> [Cell; 5] {
        Column::ALL.map(|column| match &self.status {
            Some(status) => self.cell(column, status, latest),
            None => Cell::Unavailable,
        })
    }

    fn lines(&self, latest: Option<&Latest>) -> Vec<Line> {
        let mut lines = Vec::new();
        if let Some(why) = &self.unread {
            lines.push(Line::new(Tone::Error, format!("読めませんでした: {why}")));
        }
        for column in Column::ALL {
            if let Work::Failed(why) = &self.update[column.index()] {
                lines.push(Line::new(
                    Tone::Error,
                    format!("{} を更新できませんでした: {why}", column.label()),
                ));
            }
        }
        if let (Some(latest), Some(status)) = (latest, &self.status) {
            for column in Column::ALL {
                if self.cell(column, status, Some(latest)) != Cell::Failed(UNCHECKED) {
                    continue;
                }
                for (program, _) in programs(column, status) {
                    if let Err(why) = latest.of(program) {
                        let line = format!("{} の新しい版を調べられませんでした: {why}", program.command());
                        lines.push(Line::new(Tone::Error, line));
                    }
                }
            }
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
    /// What the last 「更新を調べる」 read.
    latest: Option<Latest>,
    checking: bool,
    /// The last 「n つを更新する」, kept to say how it ended.
    updating: Option<Updating>,
    /// The installer's own update.
    installer: Work,
    /// 「閉じる」 was pressed on what is above the table.
    band_closed: bool,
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
            latest: None,
            checking: false,
            updating: None,
            installer: Work::Idle,
            band_closed: false,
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

    /// Where gasho-hub is: the machine kept, else the first row read with gasho-hub on it, this computer's first. One
    /// put on this computer is not kept: this computer's row finds it.
    pub fn hub(&self) -> Option<Target> {
        let kept = self.kept_hub.as_ref().and_then(|kept| {
            self.machines
                .iter()
                .find(|m| m.destination.as_ref().is_some_and(|d| &d.name == kept))
        });
        kept.or_else(|| {
            std::iter::once(&self.this)
                .chain(&self.machines)
                .find(|m| m.status.as_ref().is_some_and(|status| status.hub.is_some()))
        })
        .map(Machine::target)
    }

    /// Reads `row` again; one being read is read once more after.
    pub fn read(&mut self, row: RowId) -> Option<Job> {
        let m = self.machine_mut(row)?;
        if m.reading {
            m.again = true;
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
            cells: m.cells(self.latest.as_ref()),
            lines: m.lines(self.latest.as_ref()),
        }
    }

    /// What `column` of `row` shows.
    fn cell_of(&self, row: RowId, column: Column) -> Option<Cell> {
        let m = self.machine(row)?;
        Some(m.cells(self.latest.as_ref())[column.index()].clone())
    }

    /// 「インストール」 of `column` on `row`: the job to run, if the cell has that button.
    pub fn press(&mut self, row: RowId, column: Column) -> Option<Job> {
        let hub = self.hub();
        if self.replacing() || self.cell_of(row, column)? != Cell::Install {
            return None;
        }
        let m = self.machine_mut(row)?;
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
        if self.cell_of(row, Column::Claude)? != Cell::Login {
            return None;
        }
        let m = self.machine_mut(row)?;
        let path = m.status.as_ref()?.claude.as_ref()?.path.clone();
        m.logging_in = true;
        Some((m.destination.as_ref().map(|d| d.name.clone()), path))
    }

    /// 「更新を調べる」, unless it goes on, or an update does.
    pub fn check(&mut self) -> Option<Job> {
        if self.checking || self.updating() || self.replacing() {
            return None;
        }
        self.checking = true;
        Some(Job::Check)
    }

    /// Whether 「更新を調べる」 goes on.
    pub fn checking(&self) -> bool {
        self.checking
    }

    /// Whether 「n つを更新する」 goes on.
    pub fn updating(&self) -> bool {
        self.updating.as_ref().is_some_and(|u| u.done < u.total)
    }

    /// The installer's new release, if 「更新を調べる」 found one.
    pub fn installer_update(&self) -> Option<&NewInstaller> {
        self.latest.as_ref()?.installer.as_ref().ok()?.as_ref()
    }

    /// Whether work goes on, on any machine, that would stop if the installer ended.
    pub fn working(&self) -> bool {
        let mut machines = std::iter::once(&self.this).chain(&self.machines);
        self.updating()
            || machines.any(|m| {
                let mut works = m.work.iter().chain(&m.update);
                m.register == Work::Running || works.any(|work| *work == Work::Running)
            })
    }

    /// 「更新する」 of the installer, where it can replace itself and nothing else goes on.
    pub fn update_installer(&mut self) -> Option<Job> {
        if self.checking || self.working() || self.replacing() {
            return None;
        }
        let new = self.installer_update().filter(|new| new.way == Way::Replace)?;
        let version = new.version.clone();
        self.installer = Work::Running;
        Some(Job::UpdateInstaller { version })
    }

    /// Whether the installer's own update goes on, or is ready: no other work starts.
    pub fn replacing(&self) -> bool {
        self.installer == Work::Running || self.replaced()
    }

    /// Whether the installer's new version is ready, and goes in once the installer ends.
    pub fn replaced(&self) -> bool {
        self.installer.is_done()
    }

    /// Why the installer's own update failed, until it is tried again.
    pub fn installer_failure(&self) -> Option<String> {
        match &self.installer {
            Work::Failed(why) => Some(format!("インストーラーを更新できませんでした: {why}")),
            _ => None,
        }
    }

    /// The cells older than their programs' latest releases, in [`UPDATE_ORDER`].
    fn old_cells(&self) -> Vec<OldCell> {
        let Some(latest) = &self.latest else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for column in UPDATE_ORDER {
            for row in ids(self.machines.len()) {
                let Some(m) = self.machine(row) else { continue };
                if let Some(status) = &m.status
                    && matches!(m.cell(column, status, Some(latest)), Cell::Old(_))
                {
                    found.push(OldCell {
                        row,
                        column,
                        to: old_programs(column, status, latest),
                    });
                }
            }
        }
        found
    }

    /// 「n つを更新する」: the first update, the others to start one at a time as each ends.
    pub fn update_all(&mut self) -> Option<Job> {
        if self.checking || self.updating() || self.replacing() {
            return None;
        }
        let olds = self.old_cells();
        if olds.is_empty() {
            return None;
        }
        self.updating = Some(Updating {
            total: olds.len(),
            done: 0,
            failed: 0,
            versions: olds
                .iter()
                .flat_map(|old| old.to.iter().map(|(_, version)| version.clone()))
                .collect(),
            queue: olds.into(),
        });
        self.band_closed = false;
        self.next_update()
    }

    /// Starts the next update of 「n つを更新する」, if one is left.
    fn next_update(&mut self) -> Option<Job> {
        let OldCell { row, column, to } = self.updating.as_mut()?.queue.pop_front()?;
        let m = self.machine_mut(row)?;
        m.update[column.index()] = Work::Running;
        Some(Job::Update {
            row,
            column,
            destination: m.destination.clone(),
            to,
        })
    }

    /// What is above the table: nothing before 「更新を調べる」, while it goes on, or once it is closed.
    pub fn band(&self) -> Option<Band> {
        if self.band_closed || self.checking {
            return None;
        }
        if let Some(u) = &self.updating {
            return Some(if u.done < u.total {
                Band::Updating {
                    text: named(&u.versions, "に更新しています"),
                    done: u.done,
                    total: u.total,
                }
            } else if u.failed == 0 {
                Band::Done {
                    text: named(&u.versions, "に更新しました"),
                    failed: false,
                }
            } else {
                Band::Done {
                    text: format!(
                        "{} つを更新し、{} つは更新できませんでした",
                        u.total - u.failed,
                        u.failed
                    ),
                    failed: true,
                }
            });
        }
        self.latest.as_ref()?;
        let olds = self.old_cells();
        if olds.is_empty() {
            let unchecked = self
                .rows()
                .iter()
                .any(|row| row.cells.contains(&Cell::Failed(UNCHECKED)));
            let text = if unchecked {
                "調べられたものは、すべて最新の版です"
            } else {
                "すべて最新の版です"
            };
            return Some(Band::Done {
                text: text.to_owned(),
                failed: false,
            });
        }
        let versions: Vec<String> = olds
            .iter()
            .flat_map(|old| old.to.iter().map(|(_, version)| version.clone()))
            .collect();
        Some(Band::Available {
            text: named(&versions, "が出ています"),
            count: olds.len(),
            reopens: olds.iter().any(|old| old.column == Column::Desktop),
        })
    }

    /// 「閉じる」 of what is above the table.
    pub fn close_band(&mut self) {
        self.band_closed = true;
    }

    /// How `job` ended. Returns the jobs its end starts: the registration of a gasho-daemon put in, and a read of the
    /// row once its work is done.
    pub fn finished(&mut self, job: &Job, ended: Ended) -> Vec<Job> {
        let hub = self.hub();
        let row = match (job, ended) {
            (Job::Read { row, .. }, Ended::Read(result)) => {
                let Some(m) = self.machine_mut(*row) else {
                    return Vec::new();
                };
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
                if std::mem::take(&mut m.again) {
                    return self.read(*row).into_iter().collect();
                }
                // What it read is after the updates that ended: their cells say it now.
                for update in &mut m.update {
                    if update.is_done() {
                        *update = Work::Idle;
                    }
                }
                return Vec::new();
            }
            (Job::Check, Ended::Checked(latest)) => {
                self.checking = false;
                self.latest = Some(latest);
                self.updating = None;
                self.installer = Work::Idle;
                self.band_closed = false;
                // A failure of an update before is not said once the latest releases are read again.
                for m in std::iter::once(&mut self.this).chain(&mut self.machines) {
                    m.update = Default::default();
                }
                return Vec::new();
            }
            (Job::Update { row, column, .. }, Ended::Finished(result)) => {
                let failed = result.is_err();
                if let Some(m) = self.machine_mut(*row) {
                    m.update[column.index()] = match result {
                        Ok(notes) => Work::Done(notes),
                        Err(why) => Work::Failed(why),
                    };
                }
                if let Some(updating) = &mut self.updating {
                    updating.done += 1;
                    updating.failed += usize::from(failed);
                }
                let mut next: Vec<Job> = self.read(*row).into_iter().collect();
                next.extend(self.next_update());
                return next;
            }
            (Job::UpdateInstaller { .. }, Ended::Finished(result)) => {
                self.installer = match result {
                    Ok(notes) => Work::Done(notes),
                    Err(why) => Work::Failed(why),
                };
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
