# SPDX-FileCopyrightText: 2026 4rtofl
#
# SPDX-License-Identifier: MPL-2.0

# 境界を決めた理由（Decision）。どれも、決めた Issue を statement か description に書く。
import ael
import ael.ref

ael.Decision("library_draws_nothing") {
    title = "ライブラリは描かない"
    statement = "初回の流れ・表・マシンでの仕事は、GPUI に依らないライブラリ（src/lib.rs）に置き、ウィンドウ（src/main.rs・src/ui/）はそれを描くだけにする（4rtofl/Gasho.Epic#1118）。"
    rationale = "完了の条件の試験（tests/）が、ディスプレイの無い CI で、ウィンドウを開かずに流れと表と仕事を確かめるため。GPUI は Linux で Wayland か X11 を、ほかの OS でもそれぞれの描画を要る。"
    governs = [ref.component("library"), ref.component("window")]
    motivated_by = [ref.constraint("tests_without_a_display")]
    rejected_alternatives = {
        screens_hold_the_flow = "手順と表の動きを画面の中に書くと、tests/ が画面を開かずに完了の条件を確かめられない。"
    }
}

ael.Decision("window_runs_library_work") {
    title = "ウィンドウは仕事をしない"
    statement = "ウィンドウは、HTTP・SHA-256・アーカイブを自分で扱わず、ライブラリが渡す Job を別のスレッドで流して、終わりをライブラリに返す（4rtofl/Gasho.Epic#1118・#1119）。"
    rationale = "仕事がライブラリにあれば試験で確かめられ、ウィンドウのスレッドを止めない。ウィンドウでアーカイブを扱うと、manifest との突き合わせ（archive_matches_manifest）を通らない道ができる。"
    description = "AEL v0.3.0 は、1 つの package の bin から lib への `gasho_installer::…` を、中のコンポーネントへの import と読まない（ワークスペースの crate を、package 名でなくディレクトリ名で引くのと同じ件。0xff-ai/ael#138）。そのため、ここで禁じられるのは外の crate だけで、ウィンドウが ssh などライブラリのどのモジュールを使うかは AEL では確かめない。"
    governs = [ref.component("window")]
    motivated_by = [ref.invariant("archive_matches_manifest")]
}

ael.Decision("models_hand_out_jobs") {
    title = "流れと表は Job を渡すだけ"
    statement = "初回の流れと表は、押したときに始める Job を返すだけで、ssh も仕事も自分では動かさない。動かすのはウィンドウで、install::run・run_dashboard を Job ごとに別のスレッドで流す（4rtofl/Gasho.Epic#1118・#1119）。"
    rationale = "Job の終わりがその行だけを変えるので、1 台の失敗がほかのマシンの仕事を止めない。流れと表が ssh を呼ばないので、tests/ は ssh なしで行と押したときの動きを確かめられる。"
    governs = [ref.component("flow"), ref.component("dashboard")]
    motivated_by = [ref.invariant("failure_stays_on_its_machine"), ref.constraint("tests_without_a_display")]
    rejected_alternatives = {
        models_run_jobs = "流れや表が押されたときに ssh を流すと、1 台の待ちがほかの行を止め、試験は本物の ssh を要る。"
    }
}

ael.Decision("ssh_at_the_bottom") {
    title = "ssh はいちばん下"
    statement = "システムの ssh を呼ぶのは src/ssh.rs の Ssh だけにし、Ssh はその上で流れる仕事や流れを知らない（4rtofl/Gasho.Epic#1118）。"
    rationale = "BatchMode などの ssh の付け方を 1 か所に保ち、試験が Ssh の program を偽の ssh に替えるだけで、マシンでの仕事を確かめられるようにするため。"
    governs = [ref.component("ssh")]
    motivated_by = [ref.invariant("ssh_never_asks")]
}
