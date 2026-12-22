<!--
SPDX-FileCopyrightText: 2026 4rtofl

SPDX-License-Identifier: MPL-2.0
-->

# Gasho.Installer

[Gasho](https://github.com/4rtofl/Gasho.Epic) の GUI のインストーラーです。Windows・macOS・Linux で動くネイティブアプリで、インストーラーを動かした機械に Gasho のアプリ（Gasho.GPUI）を、サーバーに gasho-hub・gasho-web・gasho-daemon を入れます。

初めて開くと、次の 0〜4 の順に Gasho を入れます（[4rtofl/Gasho.Epic#1118](https://github.com/4rtofl/Gasho.Epic/issues/1118)）。4 で「完了」を押すと、ダッシュボードを開きます。そのあとは、開くとダッシュボードが出ます（[4rtofl/Gasho.Epic#1119](https://github.com/4rtofl/Gasho.Epic/issues/1119)）。

| 手順 | 入れるもの | 入れる先 |
|---|---|---|
| 0 タイトル | — | — |
| 1 Daemon | gasho-daemon | 選んだサーバー（何台でも） |
| 2 Hub | gasho-hub と gasho-web | 選んだサーバー 1 台 |
| 3 Desktop | Gasho.GPUI | このコンピューター |
| 4 Senju（Beta） | gasho-senju | 選んだ機器（入れずに完了してもよい） |

- サーバーには、その OS の `ssh` で入ります。ssh-agent と `~/.ssh/config` の鍵でつなぎ、パスワードは聞きません（`BatchMode=yes`）。一覧に出すのは、`~/.ssh/config` の `Host` と known_hosts の行き先のうち、一度接続したことのあるものです。「＋」で足せるのも、一度接続したことのある行き先だけです
- サーバーでは、`https://gasho.4rtofl.org/<daemon・hub・senju>/install.sh` を流します。gasho-daemon・Gasho.GPUI・gasho-senju は、2 の gasho-hub が出す登録コード（`gasho-hub pair`）で、その gasho-hub に登録します
- Gasho.GPUI と、このコンピューターが Windows のときの gasho-senju は、`https://gasho.4rtofl.org/<gpui・senju>/latest.json` のアーカイブを、大きさと SHA-256 を確かめたうえで展開します
- Gasho.GPUI を入れる先は、Linux が `~/.local/share/gasho/gpui/`（`$XDG_DATA_HOME`）、Windows が `%LOCALAPPDATA%\Programs\gasho-gpui\` です。macOS では、`latest.json` の `darwin-arm64-app` の zip から `Gasho Canary.app` を `/Applications` に入れます（書けなければ `~/Applications`。[4rtofl/Gasho.Epic#1441](https://github.com/4rtofl/Gasho.Epic/issues/1441)）
  - macOS と Linux では、`~/.local/bin/gasho-gpui` が、入れた実行ファイルを指します。macOS では `Gasho Canary.app/Contents/MacOS/gasho-gpui` です
  - `darwin-arm64-app` が無いか、その zip が 404 のときは、`darwin-arm64` の実行ファイルを `~/.local/share/gasho/gpui/` に入れます。`.app` を入れると、この実行ファイルは消します
  - 同じ名前で `CFBundleIdentifier` の違う `.app` があると、置き換えずに止まります
- Windows の機器は、1 と 2 の行に出しません（gasho-daemon と gasho-hub は Windows 向けがない）
- 「完了」を押したことは、設定の置き場の `gasho/installer.json` に書きます（macOS は `~/Library/Application Support`、Linux は `$XDG_CONFIG_HOME` か `~/.config`、Windows は `%APPDATA%`。`GASHO_INSTALLER_CONFIG` で置き場のファイルを変えられる）

### ダッシュボード

マシンを行、Hub・Daemon・Desktop アプリ・Senju・Claude Code を列にした表です。セルは、入っている版・「インストール」・入れられない（—）・新しい版（→ <版>）のどれかです。上の帯に、インストーラーの版とチャネル（Beta）と「更新を調べる」を出します。

- 行は、このコンピューターと、初回で「接続する」が通ったマシンと、「マシンを足す」で足したマシンです。足したマシンと Hub のマシンは `installer.json` の `machines`・`hub` に書きます
- 開くたびに、マシンごとに 1 回 SSH でつなぎ、OS と CPU、`~/.local/bin` の `gasho-hub`・`gasho-web`・`gasho-daemon`・`gasho-senju`（macOS は `/Applications/Gasho Senju.app`）の `version`、`claude --version` を読みます。このコンピューターは同じものを手元の sh で読みます。Gasho.GPUI は版を出さないので、macOS の `.app` は `Info.plist` の `CFBundleShortVersionString` を、ほかはインストーラーが入れたときに置き場に書いた `version` を読みます
- 「インストール」は、初回と同じ install.sh を流します。Daemon を入れたマシンは、Hub のマシンで `gasho-hub pair` を流して出た登録コードで、Gasho サーバーに登録します。Claude Code は `https://claude.ai/install.sh` を bash で流します
- Claude Code の列は、Daemon のあるマシンにだけ出します。入っていて誰もログインしていない（`~/.claude.json` に `oauthAccount` が無い。Linux では `~/.claude/.credentials.json` も見る）と「ログインする」を出し、押すとこのコンピューターの端末（macOS は Terminal、Linux は最初に見つかった端末、Windows は cmd）で、`ssh -t <行き先> claude` を開きます。インストーラーのウィンドウが前に戻ると、その行を読み直します
- 「—」にするのは、Hub のないマシンの Hub、Windows のマシンの Hub と Daemon、画面の無いマシンと Windows のマシンの Senju、このコンピューターのほかの Desktop アプリ、Daemon の無いマシンの Claude Code です
- 「マシンを足す」で足せるのは、初回の「＋」と同じく、一度接続したことのある行き先だけです。1 台が読めない・入れられないときは、その行に出て、ほかの行はそのままです

### 更新

「更新を調べる」は、`https://gasho.4rtofl.org/<hub・daemon・web・gpui・senju>/latest.json` の版を読み、入っている版より新しいセルに「→ <版>」を出します（[4rtofl/Gasho.Epic#1120](https://github.com/4rtofl/Gasho.Epic/issues/1120)）。表の上の「n つを更新する」で、古いセルを 1 つずつ、Gasho の画面から更新するときと同じ仕組みで更新します。

| セル | 流すもの |
|---|---|
| Hub | `gasho-hub service use <版>` のあと `gasho-web service use <版>`。gasho-web は gasho-hub の install.sh が入れるので、Hub のセルに含める（どちらかが古ければ古いセルにする） |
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
- `.ael/`：設計（コンポーネントとその境界、禁じる依存とその理由、いつも成り立つこと）。[AEL](https://ael.sh/docs/) の KCL で書き、CI の `ael` がコードと突き合わせる（[CONTRIBUTING.md の「AEL」](CONTRIBUTING.md#ael)）

## リリース

4rtofl/Gasho.Senju と同じ形で、4rtofl/Gasho.Epic の main の submodule `Gasho.Installer` が指すコミット（gitlink）から GitHub Releases に公開します。main に PR が入っても、Gasho.Epic の PR がマージされて gitlink が進むまでは公開しません。

- `.github/workflows/release.yml` は `workflow_dispatch` で起動します（4rtofl/Gasho.Epic の `infra/release-trigger` の Worker が 15 分ごとに起動する。Actions の画面から手でも起動できる）。`scripts/release.ts` が gitlink を読み、版を決めます。gitlink が読めないときは止まります
- 版は main にコミットしません。gitlink のコミットにそのままタグ `installer-v<版>` を付け、タグだけを push します。版はビルドの前に、`Cargo.toml` の `[package]` と `Cargo.lock` の `gasho-installer` に書き込むだけなので、main のソースの版は古いまま（`0.1.0`）です（タグが優先）
- 版の `x.y` は、4rtofl/Gasho.Epic の `versions.json` の系列に、最初のリリースから揃えます。最初のリリースと、系列が上がったときは `<系列>.0`。系列が同じなら、前のタグから gitlink のコミットまでに、プログラムに入るもの（`src/`・`macos/scripts/`・`Cargo.toml`・`Cargo.lock`・`rust-toolchain.toml`、`scripts/` の組み立てと詰めのスクリプト）が変わったときだけ `z` を 1 上げます
- マシンごとに、その OS のランナーで `scripts/native.ts` が `cargo build --release --locked` します
  - darwin-arm64（macos-15）：`Gasho Installer.app` にし、Developer ID で署名し、公証して ticket を staple し、`ditto` で zip にします。zip を開き直して、`codesign --verify`・`stapler validate`・`spctl --assess` で確かめます
  - linux-x64：ランナーの上の `ubuntu:22.04` のコンテナーで組みます（`scripts/linux-deps.sh`）。要る glibc が 2.35 以下であることを `objdump -T` で確かめます
  - windows-x64（windows-latest）：C のランタイムを中に入れて（`crt-static`）組みます。署名はしません（Gasho.GPUI と同じ。4rtofl/Gasho.Epic#998）
- `scripts/pack.ts` が `dist/release/` に、上の「入れ方」の 3 つのアーカイブと `manifest.json`（版と、ファイルごとの名前・SHA-256・大きさ）を作り、`scripts/check-release.ts` が中身を確かめます
- `scripts/open.ts` が、それぞれのアーカイブを、その OS のランナーで人と同じように展開して開き、ウィンドウが開くことを確かめます（`open (<machine>)`。Linux は Xvfb の画面と、Mesa のソフトウェアの描画で）。開かなければ公開しません
- 続けて `scripts/self-update.ts` が、同じランナーで、インストーラーに自分を置き換えさせます。新しい版が元の場所で開くことと、開かない版のときに前の版に戻ることを確かめます。失敗すると公開しません
- アーカイブには provenance（artifact attestations）を付けます

### macOS の署名と公証の secret

本当のリリースでは、`Gasho Installer.app` を必ず Developer ID で署名し、公証を受けます。gasho-daemon・gasho-hub・gasho-senju と同じ証明書と鍵を使います。次の Actions の secret が 1 つでも無いと、macOS の job が落ち、リリースは出ません。

| secret | 中身 |
|---|---|
| `APPLE_DEVELOPER_ID_P12` | Developer ID Application の証明書と秘密鍵の .p12 を base64 にしたもの |
| `APPLE_DEVELOPER_ID_PASSWORD` | その .p12 のパスワード |
| `APPLE_TEAM_ID` | Apple の開発者のチームの ID（10 文字）。署名のチームがこれであることを確かめる |
| `APPLE_NOTARY_KEY` | App Store Connect API の鍵（.p8）の中身 |
| `APPLE_NOTARY_KEY_ID` | その鍵の ID |
| `APPLE_NOTARY_ISSUER_ID` | その鍵の Issuer ID |

ほかに要る設定は、Actions の変数 `INSTALLER_PRERELEASE` だけです（`true` の間は pre-release として公開する。無ければ普通のリリース）。

### PR での試し

`workflow_dispatch` の workflow は、既定のブランチに入るまで手で流せません。そのため、プログラム（`src/`・`Cargo.toml`・`Cargo.lock`・`rust-toolchain.toml`）・`release.yml`・`scripts/`・`macos/scripts/` を変えた PR では、`release.yml` が試しとして流れます。

- plan は `scripts/release.ts trial` です。PR のコミットを、ソースの版（`0.1.0`）のまま組みます。gitlink・`versions.json`・GitHub の API は読みません
- 3 つの OS で組み、詰めて、本当のリリースと同じ確かめをし、3 つの OS で開きます。できたファイルは Artifact `release` に入ります（`gh run download <run> -R 4rtofl/Gasho.Installer -n release`）
- 権限は読むだけです。タグ・リリース・attestation を作らず、secret も使いません。`Gasho Installer.app` は、その run で作って捨てる証明書で署名し、公証しません

```sh
node --test scripts/*.test.ts     # スクリプトの試験（CI の scripts）
node scripts/native.ts <machine>  # native/<machine>/ に組む（darwin-arm64・linux-x64・windows-x64。その OS の上で）
node scripts/pack.ts              # native/ の分から dist/release/ を作る
node scripts/check-release.ts     # dist/release/ を確かめる
node scripts/open.ts <machine>    # dist/release/ のその機械のアーカイブを展開して開く（その OS の上で）
node scripts/self-update.ts <machine>  # そのアーカイブのインストーラーに、自分を置き換えさせる（その OS の上で）
node scripts/release.ts plan      # 次に公開する版を見る（gh が要る）
```
