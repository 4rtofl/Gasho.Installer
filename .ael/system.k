# SPDX-FileCopyrightText: 2026 4rtofl
#
# SPDX-License-Identifier: MPL-2.0

# Gasho.Installer のコンポーネントと、そのファイル。ウィンドウ（bin）と、画面を持たないライブラリ（lib）の 2 つに分け、
# ライブラリはモジュールごとに子のコンポーネントにする。
import ael
import ael.impl
import ael.ref

ael.Component("window") {
    title = "ウィンドウ"
    statement = "GPUI と egpui でインストーラーのウィンドウを開き、ライブラリの流れと表を描いて、押されたときの仕事をスレッドで流す。"
    description = "src/ui/ はライブラリを `gasho_installer::…` で使う。AEL v0.3.0 は 1 つの package の lib を package 名の path で引かないので、この依存は AEL には見えない（reasoning.k の window_runs_library_work）。"
    runtime = "bin"
    uses = [
        ael.Use(ref.component("library")) {purpose = "初回の流れとダッシュボードを描き、それが渡す Job を流す。"}
        ref.component("gpui")
        ref.component("egpui")
        ref.component("gpui_platform")
    ]
    forbids = [
        ael.Forbid(ref.component("ureq")) {per = [ref.decision("window_runs_library_work")]}
        ael.Forbid(ref.component("sha2")) {per = [ref.decision("window_runs_library_work")]}
        ael.Forbid(ref.component("flate2")) {per = [ref.decision("window_runs_library_work")]}
        ael.Forbid(ref.component("tar")) {per = [ref.decision("window_runs_library_work")]}
        ael.Forbid(ref.component("zip")) {per = [ref.decision("window_runs_library_work")]}
    ]
}

impl.Bind(ref.component("window")) {
    owns = [
        impl.glob("src/main.rs", purpose = "ウィンドウを開き、--version と、インストーラー自身の更新の引数と、GASHO_INSTALLER_QUIT_WHEN_OPEN を受ける。")
        impl.glob("src/theme.rs", purpose = "Gasho.GPUI の色。")
        impl.glob("src/ui/**", purpose = "タイトル・手順 1〜4・ダッシュボードの画面。")
        impl.glob("src/assets/**", purpose = "手順 3 の画像。")
    ]
}

ael.Component("library") {
    title = "画面を持たないライブラリ"
    statement = "初回の流れ、ダッシュボードの表、マシンでの仕事を、ウィンドウなしで動かせる形で持つ。"
    description = "src/lib.rs が各モジュールを公開する。子のコンポーネントは、この forbids を受け継ぐ。"
    runtime = "lib"
    forbids = [
        ael.Forbid(ref.component("window")) {per = [ref.decision("library_draws_nothing")]}
        ael.Forbid(ref.component("gpui")) {per = [ref.decision("library_draws_nothing")]}
        ael.Forbid(ref.component("egpui")) {per = [ref.decision("library_draws_nothing")]}
        ael.Forbid(ref.component("gpui_platform")) {per = [ref.decision("library_draws_nothing")]}
    ]
}

impl.Bind(ref.component("library")) {
    owns = [impl.glob("src/lib.rs", purpose = "ライブラリのモジュールの一覧。")]
}

ael.Component("flow") {
    title = "初回の流れ"
    statement = "手順 1〜4 の行と、押したときに始める Job と、手順を離れてよいときを決め、Job の終わりを受けてその行だけを変える。"
    parent = ref.component("library")
    satisfies = [ref.requirement("first_run_installs_gasho")]
    preserves = [ref.invariant("failure_stays_on_its_machine"), ref.invariant("windows_has_no_daemon_or_hub")]
    uses = [ref.component("hosts"), ref.component("state"), ref.component("system")]
    forbids = [
        ael.Forbid(ref.component("install")) {per = [ref.decision("models_hand_out_jobs")]}
        ael.Forbid(ref.component("update")) {per = [ref.decision("models_hand_out_jobs")]}
        ael.Forbid(ref.component("self_update")) {per = [ref.decision("models_hand_out_jobs")]}
        ael.Forbid(ref.component("release")) {per = [ref.decision("models_hand_out_jobs")]}
        ael.Forbid(ref.component("terminal")) {per = [ref.decision("models_hand_out_jobs")]}
        ael.Forbid(ref.component("ssh")) {per = [ref.decision("models_hand_out_jobs")]}
    ]
}

impl.Bind(ref.component("flow")) {
    owns = [impl.glob("src/flow.rs")]
}

ael.Component("dashboard") {
    title = "ダッシュボードの表"
    statement = "初回のあとに開く表で、マシンごとに入っているものと版を示し、読み直し・入れる・更新の Job を渡す。"
    description = "古いかどうかは update の Program・Latest・newer で比べる。update は同じモジュールでネットワークにも出るが、表が呼ぶのは比べる関数と型だけ。"
    parent = ref.component("library")
    satisfies = [ref.requirement("dashboard_keeps_machines_current")]
    preserves = [ref.invariant("failure_stays_on_its_machine"), ref.invariant("windows_has_no_daemon_or_hub")]
    uses = [
        ref.component("flow")
        ref.component("hosts")
        ref.component("status")
        ref.component("system")
        ael.Use(ref.component("update")) {purpose = "版を比べ、古いセルに新しい版を出す。"}
    ]
    forbids = [
        ael.Forbid(ref.component("install")) {per = [ref.decision("models_hand_out_jobs")]}
        ael.Forbid(ref.component("self_update")) {per = [ref.decision("models_hand_out_jobs")]}
        ael.Forbid(ref.component("release")) {per = [ref.decision("models_hand_out_jobs")]}
        ael.Forbid(ref.component("terminal")) {per = [ref.decision("models_hand_out_jobs")]}
        ael.Forbid(ref.component("ssh")) {per = [ref.decision("models_hand_out_jobs")]}
    ]
}

impl.Bind(ref.component("dashboard")) {
    owns = [impl.glob("src/dashboard.rs")]
}

ael.Component("title") {
    title = "タイトルの動き"
    statement = "タイトルの画面の動きを、時刻からロゴと輪の位置と大きさを返す関数として持つ。"
    parent = ref.component("library")
}

impl.Bind(ref.component("title")) {
    owns = [impl.glob("src/title.rs")]
}

ael.Component("install") {
    title = "マシンでの仕事"
    statement = "流れと表の Job を、ssh でマシンの sh に（このコンピューターは手元の sh に）流す台本にして走らせ、それぞれの終わりを返す。"
    description = "install.sh は、流す前にファイルに落とす（curl … | sh は、落とせなかったときに空の台本を流して成功してしまう）。"
    parent = ref.component("library")
    satisfies = [ref.requirement("first_run_installs_gasho"), ref.requirement("dashboard_keeps_machines_current")]
    preserves = [ref.invariant("failure_stays_on_its_machine")]
    uses = [
        ref.component("flow")
        ref.component("dashboard")
        ref.component("hosts")
        ref.component("ssh")
        ref.component("system")
        ref.component("release")
        ref.component("status")
        ref.component("update")
        ref.component("self_update")
    ]
}

impl.Bind(ref.component("install")) {
    owns = [impl.glob("src/install.rs")]
}

ael.Component("update") {
    title = "新しい版と更新"
    statement = "各プログラムの最新の Beta の版とインストーラーの最新の版を読み、古いものをそのマシンのやり方で更新する。"
    parent = ref.component("library")
    satisfies = [ref.requirement("dashboard_keeps_machines_current")]
    uses = [
        ref.component("dashboard")
        ref.component("install")
        ref.component("release")
        ael.Use(ref.component("self_update")) {purpose = "インストーラーが自分を置き換えられる置き場にあるかを調べる。"}
        ref.component("ssh")
        ref.component("ureq")
    ]
}

impl.Bind(ref.component("update")) {
    owns = [impl.glob("src/update.rs")]
}

ael.Component("self_update") {
    title = "インストーラー自身の更新"
    statement = "インストーラーの新しいリリースを落として確かめ、インストーラーが終わるのを待って置き換えて開き、開かなければ前の版に戻す。"
    description = "置き換えるのは、同じプログラムを --replace で起動した別のプロセス。前の版が新しい版を開くので、引数（--replace・--updated・--not-updated）と作業のフォルダの中の名前は、版が変わっても変えない。"
    parent = ref.component("library")
    satisfies = [ref.requirement("dashboard_keeps_machines_current")]
    preserves = [ref.invariant("archive_matches_manifest"), ref.invariant("installer_goes_back_when_new_one_does_not_open")]
    uses = [
        ael.Use(ref.component("release")) {purpose = "manifest とアーカイブを落とし、突き合わせて展開する。"}
        ref.component("ssh")
        ref.component("state")
        ref.component("update")
    ]
}

impl.Bind(ref.component("self_update")) {
    owns = [impl.glob("src/self_update.rs")]
}

ael.Component("release") {
    title = "Gasho.GPUI と Senju のアーカイブ"
    statement = "このコンピューターで Gasho.GPUI と Windows の Senju のアーカイブを落とし、manifest と突き合わせてから展開し、登録する。"
    parent = ref.component("library")
    satisfies = [ref.requirement("first_run_installs_gasho")]
    preserves = [ref.invariant("archive_matches_manifest"), ref.invariant("gpui_not_replaced_while_it_updates_itself")]
    uses = [
        ref.component("hosts")
        ref.component("install")
        ref.component("ssh")
        ref.component("state")
        ref.component("ureq")
        ref.component("sha2")
        ref.component("flate2")
        ref.component("tar")
        ref.component("zip")
    ]
}

impl.Bind(ref.component("release")) {
    owns = [impl.glob("src/release.rs")]
}

ael.Component("status") {
    title = "マシンに入っているもの"
    statement = "マシンかこのコンピューターに入っている Gasho のプログラムの版と Claude Code のログインを、一度の sh で読む。"
    parent = ref.component("library")
    uses = [ref.component("release"), ref.component("ssh"), ref.component("system")]
}

impl.Bind(ref.component("status")) {
    owns = [impl.glob("src/status.rs")]
}

ael.Component("system") {
    title = "マシンの OS と CPU"
    statement = "マシンの答えから、OS と CPU とデスクトップの有無を読み、sh の無い Windows も Windows と読む。"
    parent = ref.component("library")
    uses = [ref.component("ssh")]
}

impl.Bind(ref.component("system")) {
    owns = [impl.glob("src/system.rs")]
}

ael.Component("hosts") {
    title = "SSH の行き先"
    statement = "~/.ssh/config と known_hosts から一度つないだ行き先を並べ、足される行き先を ssh が知っているか確かめる。"
    parent = ref.component("library")
    preserves = [ref.invariant("only_connected_destinations")]
    uses = [ref.component("ssh"), ref.component("state")]
}

impl.Bind(ref.component("hosts")) {
    owns = [impl.glob("src/hosts.rs")]
}

ael.Component("terminal") {
    title = "ログインの端末"
    statement = "このコンピューターの端末を開き、マシンで Claude Code にログインする ssh -t を流す。"
    parent = ref.component("library")
    uses = [ref.component("install"), ref.component("ssh")]
}

impl.Bind(ref.component("terminal")) {
    owns = [impl.glob("src/terminal.rs")]
}

ael.Component("ssh") {
    title = "システムの ssh"
    statement = "システムの ssh と ssh-keygen を呼ぶただ 1 つの所で、パスワードや知らないホストの鍵を決して聞かせない。"
    parent = ref.component("library")
    preserves = [ref.invariant("ssh_never_asks")]
    forbids = [
        ael.Forbid(ref.component("flow")) {per = [ref.decision("ssh_at_the_bottom")]}
        ael.Forbid(ref.component("dashboard")) {per = [ref.decision("ssh_at_the_bottom")]}
        ael.Forbid(ref.component("install")) {per = [ref.decision("ssh_at_the_bottom")]}
        ael.Forbid(ref.component("update")) {per = [ref.decision("ssh_at_the_bottom")]}
        ael.Forbid(ref.component("self_update")) {per = [ref.decision("ssh_at_the_bottom")]}
        ael.Forbid(ref.component("release")) {per = [ref.decision("ssh_at_the_bottom")]}
        ael.Forbid(ref.component("status")) {per = [ref.decision("ssh_at_the_bottom")]}
        ael.Forbid(ref.component("system")) {per = [ref.decision("ssh_at_the_bottom")]}
        ael.Forbid(ref.component("hosts")) {per = [ref.decision("ssh_at_the_bottom")]}
        ael.Forbid(ref.component("terminal")) {per = [ref.decision("ssh_at_the_bottom")]}
    ]
}

impl.Bind(ref.component("ssh")) {
    owns = [impl.glob("src/ssh.rs")]
}

ael.Component("state") {
    title = "残す設定"
    statement = "初回を終えたことと表のマシンを installer.json に残し、Gasho.GPUI の登録を gpui.json に書く。"
    parent = ref.component("library")
    preserves = [ref.invariant("first_run_shown_once"), ref.invariant("gpui_json_keeps_other_settings")]
}

impl.Bind(ref.component("state")) {
    owns = [impl.glob("src/state.rs")]
}

ael.Component("release_tooling") {
    title = "リリースの道具"
    statement = "3 つの OS で組んで詰め、展開してウィンドウが開くのと、自分を置き換えられるのを確かめてから、Gasho.Epic の gitlink のコミットで公開する。"
    satisfies = [ref.requirement("release_opens_on_each_os")]
}

impl.Bind(ref.component("release_tooling")) {
    owns = [
        impl.glob("scripts/**", purpose = "リリースの組み立て・詰め・確かめ・公開（Node.js 24）。")
        impl.glob("macos/scripts/**", purpose = "Gasho Installer.app の組み立て・署名・公証。")
    ]
}

ael.Component("gpui") {
    title = "GPUI"
    statement = "ウィンドウを開いて描く UI のフレームワークで、Gasho.GPUI と同じ版を使う。"
    external = True
}

ael.Component("egpui") {
    title = "egpui"
    statement = "GPUI の上のボタンや入力欄などの部品で、Gasho.GPUI と同じ部品で描くために使う。"
    external = True
}

ael.Component("gpui_platform") {
    title = "GPUI の各 OS の層"
    statement = "Wayland・X11・Metal・DirectX の上で GPUI のウィンドウを開く層。"
    external = True
}

ael.Component("ureq") {
    title = "HTTP のクライアント"
    statement = "リリースの manifest とアーカイブ、GitHub のリリースの一覧を HTTP で読む。"
    external = True
}

ael.Component("sha2") {
    title = "SHA-256"
    statement = "落としたアーカイブの SHA-256 を計算し、manifest と突き合わせる。"
    external = True
}

ael.Component("flate2") {
    title = "gzip と deflate"
    statement = "tar.gz と zip のアーカイブの中身を伸ばす。"
    external = True
}

ael.Component("tar") {
    title = "tar"
    statement = "macOS と Linux のアーカイブの tar を展開する。"
    external = True
}

ael.Component("zip") {
    title = "zip"
    statement = "Windows のアーカイブの zip を展開する。"
    external = True
}
