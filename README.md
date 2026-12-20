<!--
SPDX-FileCopyrightText: 2026 4rtofl

SPDX-License-Identifier: MPL-2.0
-->

# Gasho.Installer

[Gasho](https://github.com/4rtofl/Gasho.Epic) の GUI のインストーラーです。Windows・macOS・Linux で動くネイティブアプリで、インストーラーを動かした機械に Gasho のアプリ（Gasho.GPUI）を、サーバーに gasho-hub・gasho-web・gasho-daemon を入れます。

**今は骨組みだけです。** 開くと、Gasho.GPUI と同じ色の空のウィンドウが 1 つ出ます。画面（初回の流れ・ダッシュボード）は、[4rtofl/Gasho.Epic#1065](https://github.com/4rtofl/Gasho.Epic/issues/1065) から立つ親の Issue で作ります。

## 入れ方

[Releases](https://github.com/4rtofl/Gasho.Installer/releases) から、機械に合うファイルを落として展開し、開きます。

| ファイル | 機械 | 開くもの |
|---|---|---|
| `gasho-installer-darwin-arm64.zip` | macOS（Apple シリコン） | `Gasho Installer.app`（Developer ID で署名し、公証してある） |
| `gasho-installer-linux-x64.tar.gz` | Linux（x86_64。glibc 2.35 以降: Ubuntu 22.04・Debian 12 以降） | `gasho-installer` |
| `gasho-installer-windows-x64.zip` | Windows（x64） | `gasho-installer.exe`（署名していない。初めて開くと SmartScreen が止めることがある） |

Linux では、X11 か Wayland のデスクトップの上で開きます。デスクトップに入っているライブラリ（`libxkbcommon`・`libxkbcommon-x11`・`libwayland-client`・`libxcb`・`libfontconfig`・`libfreetype` と、Vulkan か OpenGL の描画）で動きます。

## 作り

- [GPUI](https://www.gpui.rs/) と、その部品の [egpui](https://crates.io/crates/egpui) で描きます。版は Gasho.GPUI と同じで、色も Gasho.GPUI のもの（`src/theme.rs`）です
- `src/main.rs`：ウィンドウを開く。`gasho-installer --version` は版を出す。`GASHO_INSTALLER_QUIT_WHEN_OPEN=1` を付けると、ウィンドウが描かれたところで `gasho-installer: the window opened` と出して終わる（リリースの確かめが使う）
- `macos/scripts/`：`Gasho Installer.app` の組み立て（`bundle.sh`）・署名（`sign.sh`）・公証（`notarize.sh`）
- `scripts/`：リリースの組み立て・詰め・確かめ・公開（Node.js 24。npm のパッケージは使わない）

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
node scripts/release.ts plan      # 次に公開する版を見る（gh が要る）
```
