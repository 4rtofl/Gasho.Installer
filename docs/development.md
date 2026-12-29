<!--
SPDX-FileCopyrightText: 2026 4rtofl

SPDX-License-Identifier: MPL-2.0
-->

# Gasho.Installer の開発

[Gasho](https://github.com/4rtofl/Gasho.Epic) の GUI のインストーラーです。Windows・macOS・Linux で動くネイティブアプリで、インストーラーを動かした機械に Gasho のアプリ（Gasho.GPUI）を、その機械かサーバーに gasho-hub・gasho-daemon を入れます。

リリースの動きは [release.md](release.md) に、手元で確かめるコマンドと CI のチェックは [CONTRIBUTING.md](../CONTRIBUTING.md) にあります。

## 初回の流れ

初めて開くと、次の 0〜4 の順に Gasho を入れます（[4rtofl/Gasho.Epic#1118](https://github.com/4rtofl/Gasho.Epic/issues/1118)）。4 で「完了」を押すと、ダッシュボードを開きます。そのあとは、開くとダッシュボードが出ます（[4rtofl/Gasho.Epic#1119](https://github.com/4rtofl/Gasho.Epic/issues/1119)）。

| 手順 | 入れるもの | 入れる先 |
|---|---|---|
| 0 タイトル | — | — |
| 1 Daemon | gasho-daemon | このコンピューターか、選んだサーバー（何台でも） |
| 2 Hub | gasho-hub | このコンピューターか、選んだサーバーの 1 台 |
| 3 Desktop | Gasho.GPUI | このコンピューター |
| 4 Senju（Beta） | gasho-senju | 選んだ機器（入れずに完了してもよい） |

- 1・2・4 の一覧の先頭は「このコンピューター」です。このコンピューターには SSH を使わず、手元の sh で同じ install.sh を流します（[4rtofl/Gasho.Epic#1190](https://github.com/4rtofl/Gasho.Epic/issues/1190)）
- サーバーには、その OS の `ssh` で入ります。ssh-agent と `~/.ssh/config` の鍵でつなぎ、パスワードは聞きません（`BatchMode=yes`）。一覧に出すのは、`~/.ssh/config` の `Host` と known_hosts の行き先のうち、一度接続したことのあるものです。「＋」で足せるのも、一度接続したことのある行き先だけです
- サーバーでは、`https://gasho.4rtofl.org/<daemon・hub・senju>/install.sh` を流します。gasho-daemon・Gasho.GPUI・gasho-senju は、2 の gasho-hub が出す登録コード（`gasho-hub pair`）で、その gasho-hub に登録します
- gasho-hub をこのコンピューターに入れたときは、`gasho-hub pair` を手元の sh で流します。このコンピューターは `127.0.0.1` の gasho-hub に、サーバーは、そのサーバーの `SSH_CONNECTION` の先頭（インストーラーの ssh の接続元の住所）の gasho-hub に登録します
  - 接続元が IPv6 で、次の登録できない住所のときは、同じサーバーに IPv4 でつなぎ直し、そこで見える住所を使います
  - 接続元が次の住所なら、登録コードを作らずに止まり、わけと `~/.ssh/config` の `HostName` の直し方をその行に出します。公の IP アドレスとグローバルの IPv6（gasho-daemon が、暗号化されない接続として断る）、リンクローカルの IPv6（`fe80::1%eth0` のようなインターフェースの名前を URL に書けない）、`127.0.0.1` と `::1`（ポート転送を通っていて、そのサーバー自身を指す）
  - LAN の外のサーバーは、Tailscale の住所でつなぎます。このコンピューターの `~/.config/gasho/hub.env` に `GASHO_ALLOW_NETS=lan,tailscale` を書き、gasho-hub を起動し直してから登録します（既定の `lan` だけでは、gasho-hub が Tailscale の IPv4 からの接続を断る）
- Gasho.GPUI と、このコンピューターが Windows のときの gasho-senju は、`https://gasho.4rtofl.org/<gpui・senju>/latest.json` のアーカイブを、大きさと SHA-256 を確かめたうえで展開します
- Gasho.GPUI を入れる先は、Linux が `~/.local/share/gasho/gpui/`（`$XDG_DATA_HOME`）、Windows が `%LOCALAPPDATA%\Programs\gasho-gpui\` です。macOS では、`latest.json` の `darwin-arm64-app` の zip から `Gasho Canary.app` を `/Applications` に入れます（書けなければ `~/Applications`。[4rtofl/Gasho.Epic#1441](https://github.com/4rtofl/Gasho.Epic/issues/1441)）
  - macOS と Linux では、`~/.local/bin/gasho-gpui` が、入れた実行ファイルを指します。macOS では `Gasho Canary.app/Contents/MacOS/gasho-gpui` です
  - `darwin-arm64-app` が無いか、その zip が 404 のときは、`darwin-arm64` の実行ファイルを `~/.local/share/gasho/gpui/` に入れます。`.app` を入れると、この実行ファイルは消します
  - 同じ名前で `CFBundleIdentifier` の違う `.app` があると、置き換えずに止まります
- Windows の機器は、1 と 2 の行に出しません（gasho-daemon と gasho-hub は Windows 向けがない）。このコンピューターが Windows のときは、1 と 2 の「このコンピューター」の行に、入れられないことを出します
- 「完了」を押したことは、設定の置き場の `gasho/installer.json` に書きます（macOS は `~/Library/Application Support`、Linux は `$XDG_CONFIG_HOME` か `~/.config`、Windows は `%APPDATA%`。`GASHO_INSTALLER_CONFIG` で置き場のファイルを変えられる）

## ダッシュボード

マシンを行、Hub・Daemon・Desktop アプリ・Senju・Claude Code を列にした表です。セルは、入っている版・「インストール」・入れられない（—）・新しい版（→ <版>）のどれかです。上の帯に、インストーラーの版とチャネル（Beta）と「更新を調べる」を出します。

- 行は、このコンピューターと、初回で「接続する」が通ったマシンと、「マシンを足す」で足したマシンです。足したマシンと Hub のマシンは `installer.json` の `machines`・`hub` に書きます。Hub がこのコンピューターにあるときは `hub` に書かず、このコンピューターを読んで gasho-hub があれば、それを Hub にします（`hub` が無いときは、このコンピューター、ほかのマシンの順に、gasho-hub のある最初の行）
- 開くたびに、マシンごとに 1 回 SSH でつなぎ、OS と CPU、`~/.local/bin` の `gasho-hub`・`gasho-daemon`・`gasho-senju`（macOS は `/Applications/Gasho Senju.app`）の `version`、`claude --version` を読みます。このコンピューターは同じものを手元の sh で読みます。Gasho.GPUI は版を出さないので、macOS の `.app` は `Info.plist` の `CFBundleShortVersionString` を、ほかはインストーラーが入れたときに置き場に書いた `version` を読みます
- 「インストール」は、初回と同じ install.sh を流します。Daemon を入れたマシンは、Hub のマシンで `gasho-hub pair` を流して出た登録コードで、Gasho サーバーに登録します。Claude Code は `https://claude.ai/install.sh` を bash で流します
- Claude Code の列は、Daemon のあるマシンにだけ出します。入っていて誰もログインしていない（`~/.claude.json` に `oauthAccount` が無い。Linux では `~/.claude/.credentials.json` も見る）と「ログインする」を出し、押すとこのコンピューターの端末（macOS は Terminal、Linux は最初に見つかった端末、Windows は cmd）で、`ssh -t <行き先> claude` を開きます。インストーラーのウィンドウが前に戻ると、その行を読み直します
- 「—」にするのは、Hub のないマシンの Hub、Windows のマシンの Hub と Daemon、画面の無いマシンと Windows のマシンの Senju、このコンピューターのほかの Desktop アプリ、Daemon の無いマシンの Claude Code です
- 「マシンを足す」で足せるのは、初回の「＋」と同じく、一度接続したことのある行き先だけです。1 台が読めない・入れられないときは、その行に出て、ほかの行はそのままです

## 更新

「更新を調べる」は、`https://gasho.4rtofl.org/<hub・daemon・gpui・senju>/latest.json` の版を読み、入っている版より新しいセルに「→ <版>」を出します（[4rtofl/Gasho.Epic#1120](https://github.com/4rtofl/Gasho.Epic/issues/1120)）。表の上の「n つを更新する」で、古いセルを 1 つずつ、Gasho の画面から更新するときと同じ仕組みで更新します。

| セル | 流すもの |
|---|---|
| Hub | `gasho-hub service use <版>`。前から残っている gasho-web には触らない |
| Daemon | `gasho-daemon update <版>`（動いている gasho-daemon が自分を更新し、試しの期間が終わるまで待つ） |
| Senju | Senju の install.sh を登録コードなしで流す（登録はそのまま）。このコンピューターが Windows なら、動いている gasho-senju を閉じてアーカイブを展開し、`run` で起動し直す |
| Desktop アプリ | アーカイブを展開して置き換える。動いていたら、閉じてから置き換え、開き直す。macOS では、`.app` を同じフォルダの中に展開し、揃っているのを確かめてから入れ替える（失敗したら前のものに戻す）。`.app` でない実行ファイルが入っていれば、`.app` に入れ替える |

- 順番は、Hub・Daemon・Senju・Desktop アプリの列の順、同じ列の中は行の順です。1 つが失敗しても、そのセルに「更新できません」と出して、残りを続けます。更新したセルは、その行を読み直します
- 読めない `latest.json` があると、そのセルに「調べられません」と出し、行に理由を出します（ほかのセルは調べます）
- Desktop アプリを置き換える間は、置き場のフォルダの名前に `.lock` を付けたファイル（macOS と Linux は `~/.local/share/gasho/gpui.lock`、Windows は `%LOCALAPPDATA%\Programs\gasho-gpui.lock`）をロックします。ほかがロックしているときは、Desktop アプリが自分で更新しているとみて、置き換えません。Desktop アプリが自分で更新するとき（[4rtofl/Gasho.Epic#998](https://github.com/4rtofl/Gasho.Epic/issues/998)）も、置き換える間は同じファイルをロックします（Unix は `flock`、Windows は `LockFileEx`。Rust では `std::fs::File::try_lock`）

### インストーラー自身の更新

「更新を調べる」は、[Releases](https://github.com/4rtofl/Gasho.Installer/releases) に今より新しい `installer-v<版>` があるかも調べます。あると、上の帯に「インストーラー <版> が出ています」と「更新する」を出します（[4rtofl/Gasho.Epic#1199](https://github.com/4rtofl/Gasho.Epic/issues/1199)）。押すまで置き換えません。

1. そのリリースの `manifest.json` と、この機械のアーカイブを落とし、大きさと SHA-256 を確かめる。インストーラーの隣のフォルダ `.gasho-installer-update` に展開し、新しい版が `--version` に答えるかを見る。ここまでに失敗すると、何も変えずに理由を出す
2. 自分を `--replace` で起動して終わる。起動した側は、インストーラーが終わるのを待ち、今の版を `.gasho-installer-update` に移して、同じ場所に新しい版を置き、開く。置き換えるのは、macOS は `Gasho Installer.app`、Linux は `gasho-installer`、Windows は `gasho-installer.exe`
3. 新しい版は、ウィンドウを開くと `.gasho-installer-update` を前の版ごと消す。60 秒のうちに開かなければ、前の版を元の場所に戻して開き直し、理由を出す

- インストーラーを終えるので、マシンに入れたり更新したりしている間は「更新する」を押せません。落としている間は、ほかの仕事を始められません
- 同時に 2 つは更新しません（`installer.json` の隣の `installer-update.lock` をロックする）
- 置き場のフォルダに書けないときと、リリースのアーカイブを展開した形でないときは、「更新する」の代わりに、リリースのページを開く「開く」を出します
- macOS は、ブラウザーで落としたアプリを移さずに開くと、書き込めない場所に写して動かします（App Translocation）。このときは「開く」と一緒に、アプリケーションフォルダに移して開き直すと更新できることを出します

## 入れ方

[Releases](https://github.com/4rtofl/Gasho.Installer/releases) から、機械に合うファイルを落として展開し、開きます。

| ファイル | 機械 | 開くもの |
|---|---|---|
| `gasho-installer-darwin-arm64.zip` | macOS（Apple シリコン） | `Gasho Installer.app`（Developer ID で署名し、公証してある） |
| `gasho-installer-linux-x64.tar.gz` | Linux（x86_64。glibc 2.35 以降: Ubuntu 22.04・Debian 12 以降） | `gasho-installer` |
| `gasho-installer-windows-x64.zip` | Windows（x64） | `gasho-installer.exe`（署名していない。初めて開くと SmartScreen が止めることがある） |

macOS では、展開した `Gasho Installer.app` を「アプリケーション」フォルダに移してから開きます。移さずに開くと、インストーラーが自分を更新できません（上の「インストーラー自身の更新」）。

Linux では、X11 か Wayland のデスクトップの上で開きます。デスクトップに入っているライブラリ（`libxkbcommon`・`libxkbcommon-x11`・`libwayland-client`・`libxcb`・`libfontconfig`・`libfreetype` と、Vulkan か OpenGL の描画）で動きます。

## 作り

- [GPUI](https://www.gpui.rs/) と、その部品の [egpui](https://crates.io/crates/egpui) で描きます。版は Gasho.GPUI と同じで、色も Gasho.GPUI のもの（`src/theme.rs`）です
- `src/lib.rs` の下：画面を持たない初回の流れとダッシュボード。手順と行と押したときの仕事（`flow.rs`）、ダッシュボードの表と押したときの仕事（`dashboard.rs`）、マシンに入っているものと版（`status.rs`）、新しい版と更新（`update.rs`）、インストーラー自身の更新（`self_update.rs`）、SSH の行き先の一覧と確かめ（`hosts.rs`・`ssh.rs`）、機器の OS と CPU（`system.rs`）、機器に流す仕事（`install.rs`）、Gasho.GPUI と gasho-senju のアーカイブ（`release.rs`）、残す設定（`state.rs`）、「ログインする」の端末（`terminal.rs`）、タイトルの動き（`title.rs`）。`tests/` が完了の条件を確かめる
- `src/ui/`：ウィンドウの画面（タイトル・手順 1〜4・ダッシュボード）。手順 3 の画像は `src/assets/gpui-home.png`
- `src/main.rs`：ウィンドウを開く。`gasho-installer --version` は版を出す。`GASHO_INSTALLER_QUIT_WHEN_OPEN=1` を付けると、ウィンドウが描かれたところで `gasho-installer: the window opened` と出して終わる（リリースの確かめが使う）。`--replace`・`--updated`・`--not-updated` は、インストーラー自身の更新が使う（前の版が新しい版を開くので、名前と意味を変えない）
- `macos/scripts/`：`Gasho Installer.app` の組み立て（`bundle.sh`）・署名（`sign.sh`）・公証（`notarize.sh`）
- `scripts/`：リリースの組み立て・詰め・確かめ・公開（Node.js 24。npm のパッケージは使わない）
- `.ael/`：設計（コンポーネントとその境界、禁じる依存とその理由、いつも成り立つこと）。[AEL](https://ael.sh/docs/) の KCL で書き、CI の `ael` がコードと突き合わせる（[CONTRIBUTING.md の「AEL」](../CONTRIBUTING.md#ael)）
