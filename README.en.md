<!--
SPDX-FileCopyrightText: 2026 4rtofl

SPDX-License-Identifier: MPL-2.0
-->

<p align="center">
  <a href="https://gasho.app">
    <img src="./assets/readme/logo.svg" width="76" height="76" alt="Gasho logo" />
  </a>
</p>

<h1 align="center">Gasho Installer</h1>

<p align="center">
  <strong>Cross-platform GUI installer and version dashboard for setting up Gasho across your computer and remote SSH machines.</strong>
</p>

<p align="center">
  <a href="https://github.com/4rtofl/Gasho.Installer/releases"><img src="https://img.shields.io/github/v/release/4rtofl/Gasho.Installer?label=release&color=08C" alt="Latest release" /></a>
  <img src="https://img.shields.io/badge/license-MPL--2.0-08C" alt="License: MPL-2.0" />
  <img src="https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-4493F8" alt="Supported platforms: macOS, Windows, Linux" />
  <a href="https://github.com/4rtofl/Gasho.Installer"><img src="https://img.shields.io/github/stars/4rtofl/Gasho.Installer?style=flat&label=%E2%98%85&color=08C" alt="GitHub stars" /></a>
</p>

<p align="center">
  <sub><a href="./README.md">日本語</a> · <strong>English</strong></sub>
</p>

<p align="center">
  <a href="#download"><strong>Download</strong></a> ·
  <a href="https://gasho.app/docs/">Docs (ja)</a> ·
  <a href="https://gasho.app">Website</a> ·
  <a href="https://github.com/4rtofl/Gasho.Epic/issues">Issues</a>
</p>

<p align="center">
  <img src="./assets/readme/hero.webp" width="100%" alt="Illustration of the Gasho Installer dashboard listing the versions of Hub, Daemon, the desktop app, Senju, and Claude Code on three machines" />
  <br />
  <sub>Illustration only; the actual screen differs. The installer's interface is currently in Japanese.</sub>
</p>

**Gasho Installer** is a desktop app for setting up [Gasho](https://github.com/4rtofl/Gasho.GPUI), an app for running AI coding agents in parallel. It installs the desktop app on your computer, and the server (`gasho-hub`) and `gasho-daemon` on your computer or on machines you reach over SSH. It runs on macOS, Windows, and Linux.

> [!NOTE]
> Gasho Installer is currently distributed on the Beta channel.

## What you get

- **Setup in four steps.** Follow the on-screen steps for Daemon, Hub, Desktop, and Senju, choosing where each one goes.
- **Many machines from one window.** Machines you have connected to before are listed from `~/.ssh/config` and known_hosts.
- **Registration included.** `gasho-daemon`, the desktop app, and Senju are registered with your own `gasho-hub` as they are installed, with no pairing codes to type.
- **Versions at a glance.** After setup, a dashboard shows what is installed on each machine and at which version.
- **Update everything together.** Check for new versions and update outdated components one after another. If one fails, the rest still continue.
- **Claude Code, too.** Install Claude Code on machines that have Daemon, and open a terminal to sign in if you have not yet.

## Download

Download the file for your platform and extract it. Earlier versions are on [GitHub Releases](https://github.com/4rtofl/Gasho.Installer/releases).

| Platform | Download | Notes |
| --- | --- | --- |
| **macOS** (Apple Silicon) | [`gasho-installer-darwin-arm64.zip`](https://github.com/4rtofl/Gasho.Installer/releases/latest/download/gasho-installer-darwin-arm64.zip) | Signed & notarized by Apple. Move `Gasho Installer.app` to the Applications folder, then open it (if you open it without moving it, the installer cannot update itself). |
| **Windows** (x64) | [`gasho-installer-windows-x64.zip`](https://github.com/4rtofl/Gasho.Installer/releases/latest/download/gasho-installer-windows-x64.zip) | Open `gasho-installer.exe`. It is not signed, so SmartScreen may warn you the first time. |
| **Linux** (x86_64) | [`gasho-installer-linux-x64.tar.gz`](https://github.com/4rtofl/Gasho.Installer/releases/latest/download/gasho-installer-linux-x64.tar.gz) | Open `gasho-installer`. Supports Ubuntu 22.04 / Debian 12 or newer (glibc 2.35 or newer, X11 & Wayland). |

The libraries required on Linux are listed in [docs/development.md](./docs/development.md#入れ方) (ja).

## Usage

### Before you start: set up SSH key access

Daemon and Hub are installed on your Mac or Linux computer, or on Mac or Linux machines you reach over SSH. If you install them only on your computer, you can skip this step. For machines over SSH, the installer uses your computer's own `ssh` command and connects with keys from ssh-agent and `~/.ssh/config`. It cannot take a password.

Connect to each target machine once from a terminal first. The installer only lets you choose machines you have connected to before.

```sh
ssh user@host
```

### First-time setup

Open the installer and go through these steps in order.

| Step | What it installs | Where |
| --- | --- | --- |
| **1. Daemon** | `gasho-daemon`, the background program that controls agents | Your computer, or Mac or Linux machines over SSH (one or more) |
| **2. Hub** | `gasho-hub`, the server that brings your Daemons together and accepts connections from the app | Your computer, or one Mac or Linux machine over SSH |
| **3. Desktop** | The Gasho desktop app | The computer running the installer |
| **4. Senju** (Beta) | A resident app that operates the screen when an agent asks | Machines whose screen agents should operate. You can finish without it. |

Press 「完了」 (Finish) to open the dashboard. From then on, the installer opens straight to the dashboard.

### Manage machines from the dashboard

- **Install.** Use 「インストール」 (Install) in the table to add anything that is missing. "—" means it cannot be installed on that machine.
- **Update.** Press 「更新を調べる」 (Check for updates) to mark components that have a newer version with "→ version", then 「n つを更新する」 (Update n) to update them together. If the desktop app is running, it is closed, updated, and reopened.
- **Add machines.** Use 「マシンを足す」 (Add machine) to add a machine you have connected to over SSH before.

The installer does not update itself. When 「更新を調べる」 finds a newer version, a button appears that opens its release page.

## Documentation

Official user documentation is currently available in Japanese:

- [Getting Started](https://gasho.app/docs/) (ja): install to first prompt
- [Basic Usage](https://gasho.app/docs/usage/) (ja): worktrees, approvals, and shortcuts
- [How It Works](https://gasho.app/how-it-works/) (ja): data flow and self-hosted architecture
- [FAQ](https://gasho.app/faq/) (ja) / [Troubleshooting](https://gasho.app/docs/troubleshooting/) (ja)

## Development & Contributing

Gasho uses a polyrepo layout; issues and the rules shared by all repositories are managed in [4rtofl/Gasho.Epic](https://github.com/4rtofl/Gasho.Epic).

- Contribution guidelines & CI checks: [CONTRIBUTING.md](./CONTRIBUTING.md)
- Install and update internals, config paths & code layout: [docs/development.md](./docs/development.md)
- Release process, signing & notarization: [docs/release.md](./docs/release.md)

## License

Licensed under the [Mozilla Public License 2.0 (MPL-2.0)](./LICENSE). See [`REUSE.toml`](./REUSE.toml) and [`LICENSES/`](./LICENSES/) for the licenses of the logo and other third-party material.
