// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The first run's steps (1 Daemon, 2 Hub, 3 Desktop, 4 Senju): the rows each shows, what a press starts, and when
//! a step can be left. [`Flow`] keeps what each machine has; the program runs the [`Job`]s it hands out
//! ([`crate::install::run`]), each on a thread of its own, and tells it how each ended. A job's end changes its own
//! machine's row alone, so a failure on one machine leaves the work on the others going.

use crate::hosts::Destination;
use crate::state::Saved;
use crate::system::{Os, System};
#[allow(unused_imports)]
use crate::ssh::Ssh;
#[allow(unused_imports)]
use gpui::App;

/// What a row says of a machine whose OS or CPU Gasho has no release for.
const UNSUPPORTED: &str = "この機器の OS と CPU には入れられません";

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
    /// 0: the logo and 「インストールする」.
    Title,
    Step(Step),
    /// After 「完了」: the table of the machines ([`crate::dashboard`]).
    Dashboard,
}

impl Screen {
    /// What a run opens on: the title until 「完了」 of step 4 has been pressed once, the dashboard after.
    pub fn first(saved: &Saved) -> Screen {
        if saved.first_run_done {
            Screen::Dashboard
        } else {
            Screen::Title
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

/// A machine of the SSH destinations, and what is on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    pub destination: Destination,
    pub link: Link,
    pub daemon: Work,
    pub hub: Work,
    /// The registration of its gasho-daemon with gasho-hub.
    pub register: Work,
    pub senju: Work,
}

impl Machine {
    fn new(destination: Destination) -> Machine {
        Machine {
            destination,
            link: Link::default(),
            daemon: Work::default(),
            hub: Work::default(),
            register: Work::default(),
            senju: Work::default(),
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

/// Where Senju goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Here,
    Remote(Destination),
}

/// A piece of work a press (or another job's end) starts. `hub` is the machine gasho-hub is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// 「接続する」: reads what the machine is.
    Probe {
        machine: usize,
        destination: Destination,
    },
    Daemon {
        machine: usize,
        destination: Destination,
    },
    /// gasho-hub and gasho-web.
    Hub {
        machine: usize,
        destination: Destination,
    },
    /// Registers the machine's gasho-daemon with a code of `gasho-hub pair`.
    Register {
        machine: usize,
        destination: Destination,
        hub: Destination,
    },
    /// Gasho.GPUI on this computer, registered with gasho-hub.
    Gpui {
        hub: Destination,
    },
    Senju {
        row: RowId,
        target: Target,
        hub: Destination,
    },
}

/// The machines and what is on each, as the steps go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    /// This computer.
    pub here: System,
    pub machines: Vec<Machine>,
    /// Gasho.GPUI on this computer.
    pub gpui: Work,
    /// Senju on this computer.
    pub senju_here: Work,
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

fn register_lines(machine: &Machine) -> Vec<Line> {
    match &machine.register {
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
            machines: Vec::new(),
            gpui: Work::default(),
            senju_here: Work::default(),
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

    /// The machine gasho-hub is going on or went on: there is one at most.
    pub fn hub_machine(&self) -> Option<usize> {
        self.machines
            .iter()
            .position(|m| matches!(m.hub, Work::Running | Work::Done(_)))
    }

    /// The machine gasho-hub went on, once it is in.
    pub fn hub(&self) -> Option<&Destination> {
        self.machines.iter().find(|m| m.hub.is_done()).map(|m| &m.destination)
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
    /// made for it.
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
            Step::Daemon => machines
                .filter(|(_, m)| !m.is_windows())
                .map(|(at, m)| self.daemon_row(at, m))
                .collect(),
            Step::Hub => machines
                .filter(|(_, m)| !m.is_windows())
                .map(|(at, m)| self.hub_row(at, m))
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

    fn daemon_row(&self, at: usize, machine: &Machine) -> Row {
        let (action, mut lines) = match connected(machine) {
            Err(not_connected) => not_connected,
            Ok(system) if system.platform().is_none() => unavailable(UNSUPPORTED),
            Ok(_) => {
                let (action, lines) = work_action(&machine.daemon);
                // A registration that failed is tried again by installing again.
                match (action, &machine.register) {
                    (Action::Installed, Work::Failed(_)) => (Action::Retry, lines),
                    (action, _) => (action, lines),
                }
            }
        };
        lines.extend(register_lines(machine));
        Self::machine_row(at, machine, (action, lines))
    }

    fn hub_row(&self, at: usize, machine: &Machine) -> Row {
        let elsewhere = self.hub_machine().is_some_and(|hub| hub != at);
        let (action, mut lines) = match connected(machine) {
            Err(not_connected) => not_connected,
            Ok(system) if system.platform().is_none() => unavailable(UNSUPPORTED),
            Ok(_) if elsewhere => (Action::Locked, Vec::new()),
            Ok(_) => work_action(&machine.hub),
        };
        if machine.daemon.is_done() {
            lines.extend(register_lines(machine));
        }
        Self::machine_row(at, machine, (action, lines))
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
            Some(_) => work_action(&self.senju_here),
        };
        if self.here.os == Os::Mac && self.senju_here.is_done() {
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
            Ok(_) => work_action(&machine.senju),
        };
        let on_mac = matches!(&machine.link, Link::Connected(system) if system.os == Os::Mac);
        if on_mac && machine.senju.is_done() {
            lines.push(mac_permissions(&machine.destination.name));
        }
        Self::machine_row(at, machine, (action, lines))
    }

    fn running(&self, work: fn(&Machine) -> &Work) -> bool {
        self.machines.iter().any(|m| *work(m) == Work::Running)
    }

    /// Whether 「次へ」 (「完了」 on step 4) can be pressed.
    pub fn ready(&self, step: Step) -> bool {
        match step {
            Step::Daemon => self.machines.iter().any(|m| m.daemon.is_done()) && !self.running(|m| &m.daemon),
            Step::Hub => self.hub().is_some() && !self.running(|m| &m.hub) && !self.running(|m| &m.register),
            // Gasho.GPUI and Senju can be left out.
            Step::Desktop => self.gpui != Work::Running,
            Step::Senju => self.senju_here != Work::Running && !self.running(|m| &m.senju),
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
        let hub = self.hub().cloned();
        match (step, row) {
            (Step::Daemon, RowId::Machine(machine)) => {
                let m = &mut self.machines[machine];
                m.daemon = Work::Running;
                m.register = Work::Idle;
                Some(Job::Daemon {
                    machine,
                    destination: m.destination.clone(),
                })
            }
            (Step::Hub, RowId::Machine(machine)) => {
                let m = &mut self.machines[machine];
                m.hub = Work::Running;
                Some(Job::Hub {
                    machine,
                    destination: m.destination.clone(),
                })
            }
            (Step::Desktop, RowId::Here) => {
                let hub = hub?;
                self.gpui = Work::Running;
                Some(Job::Gpui { hub })
            }
            (Step::Senju, RowId::Here) => {
                let hub = hub?;
                self.senju_here = Work::Running;
                Some(Job::Senju {
                    row,
                    target: Target::Here,
                    hub,
                })
            }
            (Step::Senju, RowId::Machine(machine)) => {
                let hub = hub?;
                let m = &mut self.machines[machine];
                m.senju = Work::Running;
                Some(Job::Senju {
                    row,
                    target: Target::Remote(m.destination.clone()),
                    hub,
                })
            }
            _ => None,
        }
    }

    fn register(&mut self, machine: usize, hub: &Destination) -> Option<Job> {
        let m = self.machines.get_mut(machine)?;
        m.register = Work::Running;
        Some(Job::Register {
            machine,
            destination: m.destination.clone(),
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
        match job {
            Job::Probe { .. } => Vec::new(),
            Job::Daemon { machine, .. } => {
                self.machines[*machine].daemon = work;
                match (done, self.hub().cloned()) {
                    (true, Some(hub)) => self.register(*machine, &hub).into_iter().collect(),
                    _ => Vec::new(),
                }
            }
            Job::Hub { machine, destination } => {
                self.machines[*machine].hub = work;
                if !done {
                    return Vec::new();
                }
                let waiting: Vec<usize> = (0..self.machines.len())
                    .filter(|&at| {
                        let m = &self.machines[at];
                        m.daemon.is_done() && matches!(m.register, Work::Idle | Work::Failed(_))
                    })
                    .collect();
                waiting
                    .into_iter()
                    .filter_map(|at| self.register(at, destination))
                    .collect()
            }
            Job::Register { machine, .. } => {
                self.machines[*machine].register = work;
                Vec::new()
            }
            Job::Gpui { .. } => {
                self.gpui = work;
                Vec::new()
            }
            Job::Senju { row: RowId::Here, .. } => {
                self.senju_here = work;
                Vec::new()
            }
            Job::Senju {
                row: RowId::Machine(machine),
                ..
            } => {
                self.machines[*machine].senju = work;
                Vec::new()
            }
        }
    }
}
