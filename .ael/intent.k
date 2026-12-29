# SPDX-FileCopyrightText: 2026 4rtofl
#
# SPDX-License-Identifier: MPL-2.0

# Gasho.Installer がすること（Requirement）、守る境界（Constraint）、いつも成り立つこと（Invariant）と、それを確かめる試験。
import ael
import ael.impl
import ael.ref

ael.Requirement("first_run_installs_gasho") {
    title = "初回で Gasho を入れる"
    statement = "初回の流れで、このコンピューターか選んだマシンに gasho-daemon・gasho-hub・Senju を、このコンピューターに Gasho.GPUI を入れ、どれも gasho-hub に登録する。"
}

ael.Requirement("dashboard_keeps_machines_current") {
    title = "表でマシンを新しく保つ"
    statement = "初回のあとの表で、マシンごとに入っているものと版を示し、古いものをまとめて更新でき、インストーラー自身も更新できる。"
}

ael.Requirement("release_opens_on_each_os") {
    title = "開けるものだけを出す"
    statement = "リリースは、3 つの OS で展開してウィンドウが開くのを確かめてから公開する。"
}

ael.Constraint("tests_without_a_display") {
    title = "画面なしで試験する"
    category = "platform"
    statement = "完了の条件の試験（tests/）は、ディスプレイも GPUI も無い CI の上で、初回の流れと表とマシンでの仕事を確かめる。"
    scope = [ref.component("library")]
}

ael.Invariant("failure_stays_on_its_machine") {
    title = "失敗はそのマシンの行に"
    category = "consistency"
    statement = "1 台のマシンでの失敗は、そのマシンの行かセルにだけ出て、ほかのマシンの仕事は止まらずに続く。"
    scope = [ref.component("flow"), ref.component("dashboard"), ref.component("install")]
}

impl.Bind(ref.invariant("failure_stays_on_its_machine")) {
    verified_by = [
        impl.symbol("a_failure_on_one_machine_shows_on_its_row_and_the_others_go_on", file = "tests/flow.rs", purpose = "1 台の入れる仕事を失敗で終え、その行だけが失敗を示し、ほかの行は続けられることを確かめる。")
        impl.symbol("a_registration_failing_on_one_machine_leaves_the_others_registering", file = "tests/flow.rs", purpose = "1 台の登録の失敗で、ほかのマシンの登録が止まらないことを確かめる。")
        impl.symbol("a_failure_on_one_machine_is_its_own_and_the_others_go_on", file = "tests/install.rs", purpose = "偽の ssh で 1 台の install.sh を落とし、その台だけが失敗で終わることを確かめる。")
        impl.symbol("an_update_that_fails_says_so_on_its_cell_and_the_others_go_on", file = "tests/dashboard.rs", purpose = "表の更新で 1 つが失敗しても、そのセルだけが失敗を示し、ほかの更新が続くことを確かめる。")
    ]
}

ael.Invariant("windows_has_no_daemon_or_hub") {
    title = "Windows に Daemon と Hub を入れない"
    category = "safety"
    statement = "Windows のマシンは、gasho-daemon と gasho-hub の手順の行と表のセルに、入れる先として出ない。このコンピューターが Windows のときは、その行に入れられないことを示す。"
    scope = [ref.component("flow"), ref.component("dashboard"), ref.component("system")]
}

impl.Bind(ref.invariant("windows_has_no_daemon_or_hub")) {
    verified_by = [
        impl.symbol("a_windows_machine_is_not_a_row_of_daemon_or_hub", file = "tests/flow.rs", purpose = "Windows のマシンが手順 1 と 2 の行に無く、外したマシンとして示されることを確かめる。")
        impl.symbol("a_machine_whose_answer_is_windows_is_windows", file = "tests/flow.rs", purpose = "cmd.exe・PowerShell（英語と日本語）・Git for Windows の答えを Windows と読み、sh の無い Unix を Windows と読まないことを確かめる。")
        impl.symbol("what_does_not_go_on_a_machine_is_a_dash", file = "tests/dashboard.rs", purpose = "表で Windows のマシンの Hub と Daemon のセルが「—」になることを確かめる。")
        impl.symbol("on_windows_this_computer_says_gasho_daemon_and_gasho_hub_do_not_go_on_it", file = "tests/flow.rs", purpose = "Windows のこのコンピューターの手順 1 と 2 の行が、入れられないわけを示し、押しても仕事を渡さないことを確かめる。")
    ]
}

ael.Invariant("only_connected_destinations") {
    title = "一度つないだ行き先だけ"
    category = "security"
    statement = "一覧に出す行き先と足せる行き先は、ssh が一度つないだことのあるものだけで、ssh のオプションに読めるものは行き先にしない。"
    scope = [ref.component("hosts")]
}

impl.Bind(ref.invariant("only_connected_destinations")) {
    verified_by = [
        impl.symbol("a_destination_ssh_has_not_connected_to_is_not_added", file = "tests/hosts.rs", purpose = "known_hosts に無い行き先を足すと Unknown で断られることを確かめる。")
        impl.symbol("what_ssh_would_take_as_an_option_is_not_a_destination", file = "tests/hosts.rs", purpose = "-oProxyCommand=… のような、ssh がオプションと読むものを行き先として断ることを確かめる。")
    ]
}

ael.Invariant("ssh_never_asks") {
    title = "ssh は何も聞かない"
    category = "security"
    statement = "インストーラーが流す ssh は、パスワードも知らないホストの鍵の信頼も聞かず、聞くかわりに失敗する。"
    description = "src/ssh.rs の Ssh::run が BatchMode=yes と ConnectTimeout を付ける。インストーラーには聞くための端末が無い。"
    scope = [ref.component("ssh")]
}

impl.Bind(ref.invariant("ssh_never_asks")) {
    unverified = [impl.Gap {reason = "BatchMode=yes を付けているかを確かめる試験が無い。試験の偽の ssh は -- までのオプションを読み飛ばすので、BatchMode を外しても試験は通る。"}]
}

ael.Invariant("archive_matches_manifest") {
    title = "manifest と合うものだけ展開する"
    category = "security"
    statement = "大きさか SHA-256 が manifest と違うアーカイブは、展開も置き換えもしない。"
    scope = [ref.component("release"), ref.component("self_update")]
}

impl.Bind(ref.invariant("archive_matches_manifest")) {
    verified_by = [
        impl.symbol("an_archive_whose_size_or_sha256_is_not_the_manifests_is_refused", file = "src/release.rs", purpose = "check が、中身か大きさの違うものを断り、合うものだけを通すことを確かめる。")
        impl.symbol("an_archive_that_is_not_the_manifests_or_not_whole_is_not_put_in", file = "tests/self_update.rs", purpose = "インストーラー自身の更新が、大きさか SHA-256 の違うものと途中で切れたものを断り、今の版に触らないことを確かめる。アーカイブを落とす release の archive は、Gasho.GPUI と Senju も通る。")
    ]
}

ael.Invariant("installer_goes_back_when_new_one_does_not_open") {
    title = "開かない版からは前の版に戻る"
    category = "safety"
    statement = "インストーラーの新しい版が、置き換えたあとにウィンドウを開かなければ、前の版が元の場所に戻って開き直す。"
    scope = [ref.component("self_update")]
}

impl.Bind(ref.invariant("installer_goes_back_when_new_one_does_not_open")) {
    verified_by = [impl.symbol("a_new_version_that_does_not_open_gives_its_place_back_to_the_one_before", file = "tests/self_update.rs", purpose = "新しい版がすぐ終わるときと、開かずに止まるときに、前の版が元の場所に戻り、理由を渡されて開き直すことを確かめる。")]
}

ael.Invariant("gpui_not_replaced_while_it_updates_itself") {
    title = "自分で更新中の GPUI を置き換えない"
    category = "safety"
    statement = "Gasho.GPUI が自分を更新している間（その鍵を持つ間）は、インストーラーはその置き場を置き換えない。"
    scope = [ref.component("release")]
}

impl.Bind(ref.invariant("gpui_not_replaced_while_it_updates_itself")) {
    verified_by = [impl.symbol("gasho_gpui_is_not_replaced_while_it_replaces_itself", file = "tests/dashboard.rs", purpose = "鍵を持った間は更新が断られて古いものが残り、鍵を放すと新しいものに置き換わることを確かめる。")]
}

ael.Invariant("first_run_shown_once") {
    title = "初回の流れは一度だけ"
    category = "consistency"
    statement = "一度「完了」を押したあとは、開くたびにタイトルと手順でなく、表から始まる。"
    scope = [ref.component("state"), ref.component("flow")]
}

impl.Bind(ref.invariant("first_run_shown_once")) {
    verified_by = [impl.symbol("the_first_open_shows_the_title_and_one_after_done_the_dashboard", file = "tests/state.rs", purpose = "初めはタイトルから、完了を残したあとは表から開くことと、残したマシンを確かめる。")]
}

ael.Invariant("gpui_json_keeps_other_settings") {
    title = "gpui.json のほかの設定を残す"
    category = "consistency"
    statement = "Gasho.GPUI の登録を gpui.json に書くとき、そこにあるほかの設定を消さない。"
    scope = [ref.component("state")]
}

impl.Bind(ref.invariant("gpui_json_keeps_other_settings")) {
    verified_by = [impl.symbol("the_registration_goes_into_gpui_json_with_its_other_settings_kept", file = "tests/state.rs", purpose = "登録を書いたあとも、もとの chatTextSize などが残ることを確かめる。")]
}
