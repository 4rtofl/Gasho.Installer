// SPDX-FileCopyrightText: 2027 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 4rtofl/Gasho.Installer#64's 完了の条件 1 and 2, as far as they go without a window: what the first open shows of how
//! Gasho Canary goes in, and what the dashboard says above its table. Which of the two an open shows is in
//! `tests/state.rs`, and that the dashboard updates as before in `tests/dashboard.rs`.

use gasho_installer::canary;
use gasho_installer::system::Os;

#[test]
fn the_first_open_says_how_gasho_canary_goes_in() {
    assert_eq!(canary::DOWNLOAD_PAGE, "https://gasho.app/download/");
    for (os, computer) in [(Os::Mac, "この Mac"), (Os::Windows, "この PC"), (Os::Linux, "この PC")] {
        let [download, install, open] = canary::steps(&os);
        assert!(
            download.contains("Gasho Canary") && download.contains("ダウンロード"),
            "{download}"
        );
        assert!(install.starts_with(computer), "{install}");
        assert!(open.contains("Gasho Canary") && open.contains("セットアップ"), "{open}");
    }
}

#[test]
fn both_screens_say_no_new_version_of_the_installer_comes_out() {
    for said in [canary::ENDED, canary::DASHBOARD] {
        assert!(said.contains("新しい版は出ません"), "{said}");
    }
    // Where the dashboard's work goes on.
    assert!(canary::DASHBOARD.contains("マシンの追加と更新"));
    assert!(canary::DASHBOARD.contains("Gasho Canary"));
}
