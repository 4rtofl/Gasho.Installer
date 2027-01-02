// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! What the installer does, without its window (the program's `src/ui/` draws it):
//!
//! - [`canary`]: that the installer ended, and how Gasho Canary goes in
//! - [`flow`]: what the window opens on, and the first run's steps 1 to 4, which the last version no longer shows
//! - [`dashboard`]: the table that opens where the first run was done, of each machine and what is on it
//! - [`status`]: what is on a machine, and the versions, read over ssh
//! - [`hosts`] and [`ssh`]: the SSH destinations to list and add, through the system's `ssh`
//! - [`system`]: what a machine is (its OS, its CPU, whether it has a desktop)
//! - [`install`]: the work on a machine (gasho-daemon, gasho-hub, the registration, gasho-senju, Claude Code) and
//!   running it
//! - [`release`]: Gasho.GPUI's and Gasho.Senju's archives, fetched, checked and unpacked on this computer
//! - [`update`]: the latest releases, and the update of what is older on each machine
//! - [`self_update`]: the installer's own update, which replaces it and opens it again
//! - [`state`]: what the installer keeps between runs, and gpui.json, which it writes for Gasho.GPUI
//! - [`terminal`]: a terminal on this computer, to log in to Claude Code on a machine
//!
//! None of it uses GPUI, egpui or the window (4rtofl/Gasho.Epic#1118): `tests/` checks the steps, the table and the
//! work on a CI without a display, where no window opens. What a step or the table does, written in the window, could
//! not be checked there.

pub mod canary;
pub mod dashboard;
pub mod flow;
pub mod hosts;
pub mod install;
pub mod release;
pub mod self_update;
pub mod ssh;
pub mod state;
pub mod status;
pub mod system;
pub mod terminal;
pub mod update;
