// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The first run's steps (1 Daemon, 2 Hub, 3 Desktop, 4 Senju): the rows each shows, what a press starts, and when
//! a step can be left. [`Flow`] keeps what each machine has; the program runs the [`Job`]s it hands out
//! ([`crate::install::run`]), each on a thread of its own, and tells it how each ended. A job's end changes its own
//! machine's row alone, so a failure on one machine leaves the work on the others going.
//!
//! The installer's last version shows none of the steps ([`Screen::Guide`]); the dashboard takes its rows, targets and
//! work from here.
//!
//! The flow calls no ssh and runs no job itself, and neither does the dashboard ([`crate::dashboard`]): a wait for one
//! machine would hold up the rows of the others, and the tests of the rows and the presses would need an ssh.
//!
//! This computer is the first row of 1, 2 and 4: its work runs with its own sh, without ssh, and the others register
//! with a gasho-hub put on it.

use crate::hosts::Destination;
use crate::state::Saved;
use crate::system::{Os, System};

/// What a row says of a machine whose OS or CPU Gasho has no release for.
const UNSUPPORTED: &str = "この機器の OS と CPU には入れられません";
/// What this computer's rows of 1 and 2 say when it is Windows, which gasho-daemon and gasho-hub are not made for.
const WINDOWS_DAEMON: &str = "Windows 向けの gasho-daemon はありません";
const WINDOWS_HUB: &str = "Windows 向けの gasho-hub はありません";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Daemon,
    Hub,
    Desktop,
    Senju,
}

impl Step {
    pub const ALL: [Step; 4] = [Step::Daemon, Step::Hub, Step::Desktop, Step::Senju];

    /// From 0.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Its name in the stepper.
    pub fn label(self) -> &'static str {
        match self {
            Step::Daemon => "Daemon",
            Step::Hub => "Hub",
            Step::Desktop => "Desktop",
            Step::Senju => "Senju",
        }
    }

    pub fn next(self) -> Option<Step> {
        Step::ALL.get(self.index() + 1).copied()
    }

    pub fn previous(self) -> Option<Step> {
        self.index().checked_sub(1).map(|at| Step::ALL[at])
    }
}

/// What the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// How Gasho Canary goes in ([`crate::canary`]), in place of the steps.
    Guide,
    /// Where 「完了」 of the steps was pressed: the table of the machines ([`crate::dashboard`]).
    Dashboard,
}

impl Screen {
    /// What a run opens on: the dashboard where 「完了」 of step 4 was pressed, in an installer before the last one.
    pub fn first(saved: &Saved) -> Screen {
        if saved.first_run_done {
            Screen::Dashboard
        } else {
            Screen::Guide
        }
    }
}

/// Where one piece of work on one machine stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Work {
    #[default]
    Idle,
    Running,
    /// Done, with what the machine said to look at.
    Done(Vec<String>),
    Failed(String),
}

impl Work {
    pub(crate) fn is_done(&self) -> bool {
        matches!(self, Work::Done(_))
    }
}

/// Whether the installer has reached a machine over ssh.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Link {
    #[default]
    NotConnected,
    Connecting,
    Connected(System),
    Failed(String),
}

/// What goes on a machine, or on this computer, in steps 1, 2 and 4, and where each stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Works {
    pub daemon: Work,
    pub hub: Work,
    /// The registration of its gasho-daemon with gasho-hub.
    pub register: Work,
    pub senju: Work,
}

/// A machine of the SSH destinations, and what is on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    pub destination: Destination,
    pub link: Link,
    pub work: Works,
}

impl Machine {
    fn new(destination: Destination) -> Machine {
        Machine {
            destination,
            link: Link::default(),
            work: Works::default(),
        }
    }

    fn is_windows(&self) -> bool {
        matches!(&self.link, Link::Connected(system) if system.os == Os::Windows)
    }
}

/// A row: this computer, or a machine by its place in [`Flow::machines`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowId {
    Here,
    Machine(usize),
}

/// What the right of a row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// 「接続する」.
    Connect,
    /// 「接続中」, not pressed.
    Connecting,
    /// 「インストール」.
    Install,
    /// 「もう一度」: the last try failed.
    Retry,
    /// 「インストール」, not pressed: gasho-hub is on another machine.
    Locked,
    /// 「インストール中」, not pressed.
    Installing,
    /// 「インストール済み」.
    Installed,
    /// Why it does not go on this machine.
    Unavailable(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Muted,
    Success,
    Warning,
    Error,
}

/// A line under a row's system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub tone: Tone,
    pub text: String,
}

impl Line {
    pub(crate) fn new(tone: Tone, text: impl Into<String>) -> Line {
        Line {
            tone,
            text: text.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: RowId,
    pub name: String,
    /// `user@host`, or nothing when it is the name.
    pub address: String,
    pub here: bool,
    /// `Ubuntu 24.04 · x86_64`, or 「未接続」.
    pub system: String,
    pub action: Action,
    pub lines: Vec<Line>,
}

/// This computer, or a machine of the SSH destinations: where a piece of work goes, and where gasho-hub is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Here,
    Remote(Destination),
}

impl Target {
    /// The name ssh is given for the machine, `None` for this computer: what the work on a machine takes
    /// ([`crate::install`]).
    pub fn name(&self) -> Option<&str> {
        match self {
            Target::Here => None,
            Target::Remote(destination) => Some(&destination.name),
        }
    }
}

/// A piece of work a press (or another job's end) starts: `target` is where it goes, `hub` where gasho-hub is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// 「接続する」: reads what the machine is.
    Probe {
        machine: usize,
        destination: Destination,
    },
    Daemon {
        row: RowId,
        target: Target,
    },
    /// gasho-hub.
    Hub {
        row: RowId,
        target: Target,
    },
    /// Registers the gasho-daemon of `target` with a code of `gasho-hub pair`.
    Register {
        row: RowId,
        target: Target,
        hub: Target,
    },
    /// Gasho.GPUI on this computer, registered with gasho-hub.
    Gpui {
        hub: Target,
    },
    Senju {
        row: RowId,
        target: Target,
        hub: Target,
    },
}

/// The machines and what is on each, as the steps go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    /// This computer.
    pub here: System,
    /// What goes on this computer in steps 1, 2 and 4.
    pub this: Works,
    pub machines: Vec<Machine>,
    /// Gasho.GPUI on this computer.
    pub gpui: Work,
}

/// The system of a connected machine, or the action of one that is not.
fn connected(machine: &Machine) -> Result<&System, (Action, Vec<Line>)> {
    match &machine.link {
        Link::Connected(system) => Ok(system),
        Link::NotConnected => Err((Action::Connect, Vec::new())),
        Link::Connecting => Err((Action::Connecting, Vec::new())),
        Link::Failed(why) => Err((
            Action::Connect,
            vec![Line::new(Tone::Error, format!("接続できませんでした: {why}"))],
        )),
    }
}

fn work_action(work: &Work) -> (Action, Vec<Line>) {
    match work {
        Work::Idle => (Action::Install, Vec::new()),
        Work::Running => (Action::Installing, Vec::new()),
        Work::Done(notes) => (
            Action::Installed,
            notes
                .iter()
                .map(|note| Line::new(Tone::Warning, note.clone()))
                .collect(),
        ),
        Work::Failed(why) => (
            Action::Retry,
            vec![Line::new(Tone::Error, format!("入れられませんでした: {why}"))],
        ),
    }
}

fn register_lines(work: &Works) -> Vec<Line> {
    match &work.register {
        Work::Idle => Vec::new(),
        Work::Running => vec![Line::new(Tone::Muted, "Gasho サーバーに登録しています")],
        Work::Done(_) => vec![Line::new(Tone::Success, "Gasho サーバーに登録しました")],
        Work::Failed(why) => vec![Line::new(
            Tone::Error,
            format!("Gasho サーバーに登録できませんでした: {why}"),
        )],
    }
}

fn unavailable(why: &str) -> (Action, Vec<Line>) {
    (Action::Unavailable(why.to_owned()), Vec::new())
}

/// The macOS settings Senju needs, which only the person at the Mac can give.
pub(crate) fn mac_permissions(name: &str) -> Line {
    Line::new(
        Tone::Warning,
        format!("{name} で、画面収録とアクセシビリティを許可してください"),
    )
}

impl Flow {
    pub fn new(here: System) -> Flow {
        Flow {
            here,
            this: Works::default(),
            machines: Vec::new(),
            gpui: Work::default(),
        }
    }

    /// Adds a machine, unless one has its name: its place in [`Flow::machines`] either way.
    pub fn add(&mut self, destination: Destination) -> usize {
        if let Some(at) = self
            .machines
            .iter()
            .position(|m| m.destination.name == destination.name)
        {
            return at;
        }
        self.machines.push(Machine::new(destination));
        self.machines.len() - 1
    }

    /// The rows of 1 and 2: this computer's first.
    fn ids(&self) -> impl Iterator<Item = RowId> {
        std::iter::once(RowId::Here).chain((0..self.machines.len()).map(RowId::Machine))
    }

    fn works(&self, row: RowId) -> Option<&Works> {
        match row {
            RowId::Here => Some(&self.this),
            RowId::Machine(at) => self.machines.get(at).map(|m| &m.work),
        }
    }

    fn works_mut(&mut self, row: RowId) -> Option<&mut Works> {
        match row {
            RowId::Here => Some(&mut self.this),
            RowId::Machine(at) => self.machines.get_mut(at).map(|m| &mut m.work),
        }
    }

    /// Where `row`'s work goes.
    fn target(&self, row: RowId) -> Option<Target> {
        match row {
            RowId::Here => Some(Target::Here),
            RowId::Machine(at) => Some(Target::Remote(self.machines.get(at)?.destination.clone())),
        }
    }

    /// The row gasho-hub is going on or went on: there is one at most.
    fn hub_machine(&self) -> Option<RowId> {
        self.ids().find(|&row| {
            self.works(row)
                .is_some_and(|w| matches!(w.hub, Work::Running | Work::Done(_)))
        })
    }

    /// Where gasho-hub went, once it is in.
    pub fn hub(&self) -> Option<Target> {
        let row = self
            .ids()
            .find(|&row| self.works(row).is_some_and(|w| w.hub.is_done()))?;
        self.target(row)
    }

    /// The machines ssh reached (「接続する」 read what they are), by the names ssh is given: what the dashboard keeps
    /// after 「完了」.
    pub fn reached(&self) -> Vec<String> {
        self.machines
            .iter()
            .filter(|m| matches!(m.link, Link::Connected(_)))
            .map(|m| m.destination.name.clone())
            .collect()
    }

    /// The machines a step leaves out of its rows: Windows ones from 1 and 2, as gasho-daemon and gasho-hub are not
    /// made for it. This computer stays in them, and says why it does not take them.
    pub fn left_out(&self, step: Step) -> Vec<String> {
        match step {
            Step::Daemon | Step::Hub => self
                .machines
                .iter()
                .filter(|m| m.is_windows())
                .map(|m| m.destination.name.clone())
                .collect(),
            Step::Desktop | Step::Senju => Vec::new(),
        }
    }

    pub fn rows(&self, step: Step) -> Vec<Row> {
        let machines = self.machines.iter().enumerate();
        match step {
            Step::Daemon => std::iter::once(self.daemon_row(RowId::Here, &self.this))
                .chain(
                    machines
                        .filter(|(_, m)| !m.is_windows())
                        .map(|(at, m)| self.daemon_row(RowId::Machine(at), &m.work)),
                )
                .collect(),
            Step::Hub => std::iter::once(self.hub_row(RowId::Here, &self.this))
                .chain(
                    machines
                        .filter(|(_, m)| !m.is_windows())
                        .map(|(at, m)| self.hub_row(RowId::Machine(at), &m.work)),
                )
                .collect(),
            Step::Desktop => vec![self.gpui_row()],
            Step::Senju => std::iter::once(self.senju_here_row())
                .chain(machines.map(|(at, m)| self.senju_row(at, m)))
                .collect(),
        }
    }

    fn machine_row(at: usize, machine: &Machine, (action, lines): (Action, Vec<Line>)) -> Row {
        let address = machine.destination.address();
        Row {
            id: RowId::Machine(at),
            name: machine.destination.name.clone(),
            address: if address == machine.destination.name {
                String::new()
            } else {
                address
            },
            here: false,
            system: match &machine.link {
                Link::Connected(system) => system.label(),
                _ => "未接続".to_owned(),
            },
            action,
            lines,
        }
    }

    fn here_row(&self, (action, lines): (Action, Vec<Line>)) -> Row {
        Row {
            id: RowId::Here,
            name: "このコンピューター".to_owned(),
            address: String::new(),
            here: true,
            system: self.here.label(),
            action,
            lines,
        }
    }

    /// `row` (this computer, or a machine), showing `state`.
    fn row(&self, row: RowId, state: (Action, Vec<Line>)) -> Row {
        match row {
            RowId::Here => self.here_row(state),
            RowId::Machine(at) => Self::machine_row(at, &self.machines[at], state),
        }
    }

    /// The system of `row`: this computer's, or a connected machine's. A machine not connected has the action to
    /// show in its place.
    fn system(&self, row: RowId) -> Result<&System, (Action, Vec<Line>)> {
        match row {
            RowId::Here => Ok(&self.here),
            RowId::Machine(at) => connected(&self.machines[at]),
        }
    }

    fn daemon_row(&self, row: RowId, works: &Works) -> Row {
        let (action, mut lines) = match self.system(row) {
            Err(not_connected) => not_connected,
            // This computer: a Windows machine is not a row of 1.
            Ok(system) if system.os == Os::Windows => unavailable(WINDOWS_DAEMON),
            Ok(system) if system.platform().is_none() => unavailable(UNSUPPORTED),
            Ok(_) => {
                let (action, lines) = work_action(&works.daemon);
                // A registration that failed is tried again by installing again.
                match (action, &works.register) {
                    (Action::Installed, Work::Failed(_)) => (Action::Retry, lines),
                    (action, _) => (action, lines),
                }
            }
        };
        lines.extend(register_lines(works));
        self.row(row, (action, lines))
    }

    fn hub_row(&self, row: RowId, works: &Works) -> Row {
        let elsewhere = self.hub_machine().is_some_and(|hub| hub != row);
        let (action, mut lines) = match self.system(row) {
            Err(not_connected) => not_connected,
            // This computer: a Windows machine is not a row of 2.
            Ok(system) if system.os == Os::Windows => unavailable(WINDOWS_HUB),
            Ok(system) if system.platform().is_none() => unavailable(UNSUPPORTED),
            Ok(_) if elsewhere => (Action::Locked, Vec::new()),
            Ok(_) => work_action(&works.hub),
        };
        if works.daemon.is_done() {
            lines.extend(register_lines(works));
        }
        self.row(row, (action, lines))
    }

    fn gpui_row(&self) -> Row {
        let state = match self.here.platform() {
            None => unavailable("この機器向けの Gasho.GPUI はありません"),
            Some(_) => work_action(&self.gpui),
        };
        self.here_row(state)
    }

    fn senju_here_row(&self) -> Row {
        let (action, mut lines) = match self.here.platform() {
            None => unavailable("この機器向けの Senju はありません"),
            Some(_) => work_action(&self.this.senju),
        };
        if self.here.os == Os::Mac && self.this.senju.is_done() {
            lines.push(mac_permissions("このコンピューター"));
        }
        self.here_row((action, lines))
    }

    fn senju_row(&self, at: usize, machine: &Machine) -> Row {
        let (action, mut lines) = match connected(machine) {
            Err(not_connected) => not_connected,
            Ok(system) if system.os == Os::Windows => unavailable("Windows の機器には、ここからは入れられません"),
            Ok(system) if !system.desktop => unavailable("デスクトップ環境がありません"),
            Ok(system) if system.platform().is_none() => unavailable(UNSUPPORTED),
            Ok(_) => work_action(&machine.work.senju),
        };
        let on_mac = matches!(&machine.link, Link::Connected(system) if system.os == Os::Mac);
        if on_mac && machine.work.senju.is_done() {
            lines.push(mac_permissions(&machine.destination.name));
        }
        Self::machine_row(at, machine, (action, lines))
    }

    /// What goes on this computer and on each machine.
    fn all(&self) -> impl Iterator<Item = &Works> {
        std::iter::once(&self.this).chain(self.machines.iter().map(|m| &m.work))
    }

    fn running(&self, work: fn(&Works) -> &Work) -> bool {
        self.all().any(|w| *work(w) == Work::Running)
    }

    /// Whether 「次へ」 (「完了」 on step 4) can be pressed.
    pub fn ready(&self, step: Step) -> bool {
        match step {
            Step::Daemon => self.all().any(|w| w.daemon.is_done()) && !self.running(|w| &w.daemon),
            Step::Hub => self.hub().is_some() && !self.running(|w| &w.hub) && !self.running(|w| &w.register),
            // Gasho.GPUI and Senju can be left out.
            Step::Desktop => self.gpui != Work::Running,
            Step::Senju => !self.running(|w| &w.senju),
        }
    }

    /// 「接続する」 on a machine.
    pub fn connect(&mut self, machine: usize) -> Option<Job> {
        let m = self.machines.get_mut(machine)?;
        if !matches!(m.link, Link::NotConnected | Link::Failed(_)) {
            return None;
        }
        m.link = Link::Connecting;
        Some(Job::Probe {
            machine,
            destination: m.destination.clone(),
        })
    }

    /// How a [`Job::Probe`] ended.
    pub fn probed(&mut self, machine: usize, result: Result<System, String>) {
        if let Some(m) = self.machines.get_mut(machine) {
            m.link = match result {
                Ok(system) => Link::Connected(system),
                Err(why) => Link::Failed(why),
            };
        }
    }

    /// 「インストール」 (or 「もう一度」) on a row of `step`: the job to run, if the row has that button.
    pub fn install(&mut self, step: Step, row: RowId) -> Option<Job> {
        let action = self.rows(step).into_iter().find(|r| r.id == row)?.action;
        if !matches!(action, Action::Install | Action::Retry) {
            return None;
        }
        let hub = self.hub();
        let target = self.target(row)?;
        match step {
            Step::Daemon => {
                let works = self.works_mut(row)?;
                works.daemon = Work::Running;
                works.register = Work::Idle;
                Some(Job::Daemon { row, target })
            }
            Step::Hub => {
                self.works_mut(row)?.hub = Work::Running;
                Some(Job::Hub { row, target })
            }
            Step::Desktop => {
                let hub = hub?;
                self.gpui = Work::Running;
                Some(Job::Gpui { hub })
            }
            Step::Senju => {
                let hub = hub?;
                self.works_mut(row)?.senju = Work::Running;
                Some(Job::Senju { row, target, hub })
            }
        }
    }

    fn register(&mut self, row: RowId, hub: &Target) -> Option<Job> {
        let target = self.target(row)?;
        self.works_mut(row)?.register = Work::Running;
        Some(Job::Register {
            row,
            target,
            hub: hub.clone(),
        })
    }

    /// How a job other than [`Job::Probe`] ended: with what the machine said to look at, or why it failed. Returns the
    /// jobs its end starts: the registrations of gasho-daemons, once gasho-hub is in.
    pub fn finished(&mut self, job: &Job, result: Result<Vec<String>, String>) -> Vec<Job> {
        let work = match result {
            Ok(notes) => Work::Done(notes),
            Err(why) => Work::Failed(why),
        };
        let done = work.is_done();
        let Some(slot) = (match job {
            Job::Probe { .. } => None,
            Job::Gpui { .. } => Some(&mut self.gpui),
            Job::Daemon { row, .. } => self.works_mut(*row).map(|w| &mut w.daemon),
            Job::Hub { row, .. } => self.works_mut(*row).map(|w| &mut w.hub),
            Job::Register { row, .. } => self.works_mut(*row).map(|w| &mut w.register),
            Job::Senju { row, .. } => self.works_mut(*row).map(|w| &mut w.senju),
        }) else {
            return Vec::new();
        };
        *slot = work;
        if !done {
            return Vec::new();
        }
        match job {
            Job::Daemon { row, .. } => match self.hub() {
                Some(hub) => self.register(*row, &hub).into_iter().collect(),
                None => Vec::new(),
            },
            Job::Hub { target, .. } => {
                let waiting: Vec<RowId> = self
                    .ids()
                    .filter(|&row| {
                        self.works(row)
                            .is_some_and(|w| w.daemon.is_done() && matches!(w.register, Work::Idle | Work::Failed(_)))
                    })
                    .collect();
                waiting
                    .into_iter()
                    .filter_map(|row| self.register(row, target))
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}
