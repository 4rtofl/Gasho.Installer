// SPDX-FileCopyrightText: 2027 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The installer's end (4rtofl/Gasho.Epic#2170): Gasho Canary does what it did, so no version comes after this one.
//! What the first open says of how Gasho Canary goes in, and what the dashboard says above its table.
//!
//! No later version can put these words right, so they name no file and no package manager: the page does, and changes
//! with them.

use crate::system::Os;

/// Where Gasho Canary is, for each OS.
pub const DOWNLOAD_PAGE: &str = "https://gasho.app/download/";
/// The button that opens [`DOWNLOAD_PAGE`].
pub const OPEN_PAGE: &str = "ダウンロードのページを開く";

/// Under the steps of the first open.
pub const ENDED: &str = "Gasho インストーラーの新しい版は出ません。";
/// Above the dashboard's table.
pub const DASHBOARD: &str = "Gasho インストーラーの新しい版は出ません。マシンの追加と更新は、Gasho Canary で行えます。";

/// The heading of the first open.
pub const HEADING: &str = "Gasho Canary で始める";

/// How Gasho Canary goes in on this computer, whose OS is `os`.
pub fn steps(os: &Os) -> [&'static str; 3] {
    [
        "Gasho Canary をダウンロードする",
        match os {
            Os::Mac => "この Mac に入れる",
            _ => "この PC に入れる",
        },
        "Gasho Canary を開いて、セットアップを進める",
    ]
}
