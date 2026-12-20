// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! What the installer's first run does, without its window (the program's `src/ui/` draws it):
//!
//! - [`flow`]: the steps 1 to 4, the rows they show and what a press starts
//! - [`hosts`] and [`ssh`]: the SSH destinations to list and add, through the system's `ssh`
//! - [`system`]: what a machine is (its OS, its CPU, whether it has a desktop)
//! - [`install`]: the work on a machine (gasho-daemon, gasho-hub, the registration, gasho-senju) and running it
//! - [`release`]: Gasho.GPUI's and Gasho.Senju's archives, fetched, checked and unpacked on this computer
//! - [`state`]: what the installer keeps between runs, and gpui.json, which it writes for Gasho.GPUI
//! - [`title`]: the title's animation, frame by frame

pub mod flow;
pub mod hosts;
pub mod install;
pub mod release;
pub mod ssh;
pub mod state;
pub mod system;
pub mod title;
