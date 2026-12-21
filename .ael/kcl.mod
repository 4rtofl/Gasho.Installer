# SPDX-FileCopyrightText: 2026 4rtofl
#
# SPDX-License-Identifier: MPL-2.0

# AEL（0xff-ai/ael の v0.3.0）の仕様のパッケージ。`ael init` が書く形のまま。.gen/ は ael が作る（.ael/.gitignore）。
[package]
name = "gasho_installer"
edition = "v0.13.3"
version = "0.1.0"

[dependencies]
ael = { path = ".gen/ael" }
packs = { path = ".gen/packs" }

[ael]
# Repository-relative globs excluded from source indexing.
ignore = []
