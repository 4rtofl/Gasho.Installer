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
  <strong>There will be no new versions of Gasho Installer. Use Gasho Canary instead.</strong>
</p>

<p align="center">
  <sub><a href="./README.md">日本語</a> · <strong>English</strong></sub>
</p>

<p align="center">
  <a href="https://gasho.app/download/"><strong>Download Gasho Canary</strong></a> ·
  <a href="https://gasho.app/docs/">Docs (ja)</a> ·
  <a href="https://gasho.app">Website</a> ·
  <a href="https://github.com/4rtofl/Gasho.Epic/issues">Issues</a>
</p>

**Gasho Installer** was an app for setting up [Gasho](https://github.com/4rtofl/Gasho.GPUI) on your computer and on machines you reach over SSH. Gasho Canary now does this itself, so the installer has ended.

## New to Gasho

Install Gasho Canary from the [download page](https://gasho.app/download/) and open it. Setup continues inside the app.

- **To use Gasho on this computer only:** choose the quick setup
- **To run agents on machines you reach over SSH:** choose the server setup

## If you used Gasho Installer

The app, `gasho-hub`, and `gasho-daemon` it installed keep working. You do not need to reinstall them.

- Add and update machines from Gasho Canary
- On a computer where you used Gasho Installer before, its dashboard still opens and can still update what is installed
- Published versions stay on [GitHub Releases](https://github.com/4rtofl/Gasho.Installer/releases)

## Development documents

- Internals & code layout: [docs/development.md](./docs/development.md) (ja)
- Contribution guidelines & CI checks: [CONTRIBUTING.md](./CONTRIBUTING.md) (ja)
- Release process, signing & notarization: [docs/release.md](./docs/release.md) (ja)

Report bugs and request features at [4rtofl/Gasho.Epic](https://github.com/4rtofl/Gasho.Epic/issues).

## License

Licensed under the [Mozilla Public License 2.0 (MPL-2.0)](./LICENSE). See [`REUSE.toml`](./REUSE.toml) and [`LICENSES/`](./LICENSES/) for the licenses of the logo and other third-party material.
