<!--
SPDX-FileCopyrightText: 2026 4rtofl

SPDX-License-Identifier: MPL-2.0
-->

# Gasho.Installer への貢献

貢献の決まり（Issue の立て方、ブランチ、PR、レビューとマージ、リリース）は、Gasho のすべてのリポジトリで共通で、[Gasho.Epic の CONTRIBUTING.md](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md) にあります。ここには、このリポジトリだけのことを書きます。

## 必須のチェック

main のルールセットは、PR に次のチェックを求めます。すべて通らないと、マージできません。

- `fmt`（`reuse lint` も流す。下の「著作権とライセンスの表示」）
- `clippy (linux-x64)`
- `test (linux-x64)`
- `darwin-arm64`（macOS のランナーで clippy と test を流す）
- `windows-x64`（Windows のランナーで clippy と test を流す）
- `scripts`（リリースのスクリプト `scripts/*.ts` の試験と、シェルのスクリプトの構文）
- `epic-approved`（承認の要る Epic の sub PR を、その Epic の PR が承認されるまで main に入れない。[4rtofl/Gasho.Epic#894](https://github.com/4rtofl/Gasho.Epic/issues/894)）
  - 承認の要る Epic（Epic の bot が、その Epic の PR に承認を求めるもの）の sub PR では、Epic の PR が承認されるまで pending のままです。承認されると、Epic の bot が success にします
  - ほかの PR（承認の要らない Epic の sub PR、sub PR でない PR）には、Gasho.Epic の sub PR の bot（Gasho Triage の App。`.github/workflows/sub-pr-auto-merge.yml`）が、すぐ success を付けます
  - fork からの PR には付きません。fork からの PR は受け付けません（[Gasho.Epic の CONTRIBUTING.md](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md)）
  - 判定と付け方は、[Gasho.Epic の README の「sub PR の自動マージ」](https://github.com/4rtofl/Gasho.Epic/blob/main/README.md#承認の要る-epic-の-sub-prepic-approved)にあります

ほかに、プログラム（`src/`・`Cargo.toml`・`Cargo.lock`・`rust-toolchain.toml`）・`release.yml`・`scripts/`・`macos/scripts/` を変えた PR では、`release.yml` の試しが流れます（`native (<machine>)`・`pack`・`open (<machine>)`。下の「リリース」）。必須ではありませんが、`open (<machine>)` が落ちた PR は、その OS でウィンドウが開かないか、インストーラーが自分を更新できないので、直してからマージします。

### 製品コードに触れない PR で省くもの

次のファイルだけを変えた PR では、CI は clippy と試験を流しません（[4rtofl/Gasho.Epic#2221](https://github.com/4rtofl/Gasho.Epic/issues/2221)）。一覧は [`scripts/ci-light.ts`](scripts/ci-light.ts) にあります。

- 根の `*.md`（`README.md`・`CONTRIBUTING.md`・`AGENTS.md` など）、`docs/`、`assets/readme/`
- `LICENSE`・`LICENSES/`・`REUSE.toml`
- `.github/ISSUE_TEMPLATE/`・`.github/chusai.json`・`.github/workflows/chusai.yml`・`.github/workflows/sub-pr-auto-merge.yml`

省くのは、`clippy (linux-x64)`・`test (linux-x64)`・`darwin-arm64`・`windows-x64` の中身です。チェックは同じ名前で付き、成功します。`darwin-arm64` と `windows-x64` も `ubuntu-latest` で終わり、macOS と Windows のランナーを待ちません。`fmt`（`reuse lint` も）と `scripts` は、いつも流れます。

- 一覧に無いファイルを 1 つでも変えた・消した・移した PR では、すべて流れます。`scripts/` と `ci.yml`・`release.yml` を変えた PR も同じです
- 判定は、job `light` が、PR のマージのコミットと main の側の親を比べて行います。判定できないとき、判定が落ちたとき、main への push では、すべて流れます
- base が main でない PR（積んだ PR）では判定せず、すべて流します。base が main に変わっても CI は流れ直さず、下の PR のコードを確かめないまま、省いた成功のチェックが残るためです
- 判定には main の側の `scripts/ci-light.ts` を使うので、一覧を変えた PR は、変える前の一覧で判定されます
- 一覧に足すのは、製品のビルドにも試験にも使われないと、コード（`include_str!` など・`scripts/`・`macos/scripts/`・workflow）を検索して確かめたものだけです。迷ったら足しません
- `ci.yml` の `linux` と `other` に手順を足すときは、`if: env.LIGHT != 'true'` を付けます（`scripts/ci-light.test.ts` が確かめます）

必須のチェックや、下の「手元で確かめる」のコマンドを変えたときは、このファイルを同じ PR で直します。[Gasho.Epic の CONTRIBUTING.md](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md) の必須のチェックの表も、同じ親の Issue の中で直します（[この決まりを変えるとき](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md#この決まりを変えるとき)）。

## 手元で確かめる

PR を出す前に、手元で流すのは次の軽い確かめだけです（[Gasho.Epic の CONTRIBUTING.md の「ビルドと試験」](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md#ビルドと試験)）。

```sh
cargo fmt --all --check
pipx run reuse==6.3.0 lint
node --test scripts/*.test.ts      # リリースのスクリプトを変えたとき（Node.js 24）
```

`cargo build`・`cargo clippy`・`cargo test` は手元で流さず、PR の CI に任せます。落ちたら、次で読んで直します。

```sh
gh pr checks <PR の番号> -R 4rtofl/Gasho.Installer
gh run view <run の ID> -R 4rtofl/Gasho.Installer --log-failed
```

試す前にマージされたくないときは、Draft の PR（`gh pr create --draft`）で CI を回します。sub PR の自動マージは Draft を対象にしませんが、CI の `pull_request` は Draft でも走ります。手元でビルドするのは、利用者が頼んだときと、GitHub Actions が使えないときだけです。そのとき Linux で組むには、GPUI のために `sudo apt-get install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libfontconfig-dev libfreetype-dev`（Debian・Ubuntu）が要ります。

できたものが要るとき（画面を撮る、動きを確かめる）は、手元でビルドせず、PR の `release.yml` の試しの Artifact `release` を受け取ります（`gh run download <run> -R 4rtofl/Gasho.Installer -n release -D release`）。3 つの OS のアーカイブが入っています。

## リリース

リリースの決まり（Gasho.Epic の main の gitlink からだけ出すこと、版の系列）は [Gasho.Epic の CONTRIBUTING.md](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md) に、動きの細かいところは [docs/release.md の「リリース」](docs/release.md#リリース)にあります。ここには、このリポジトリで要るものを書きます。

- タグ：`installer-v<版>`（例：`installer-v1.107.0`）。`scripts/release.ts` が gitlink のコミットに打ち、タグだけを push します。手で打たず、版も手で上げません
- 成果物：`gasho-installer-darwin-arm64.zip`（`Gasho Installer.app`）・`gasho-installer-linux-x64.tar.gz`（`gasho-installer`）・`gasho-installer-windows-x64.zip`（`gasho-installer.exe`）・`manifest.json`、それぞれの attestation
- 起動：4rtofl/Gasho.Epic の Worker（`infra/release-trigger`）が、15 分ごとに `release.yml` を `workflow_dispatch` で起動します（Gasho.Senju と同じ Cron）。手でも起動できます
- 公開の前に、3 つの OS のランナーで、展開して開き、ウィンドウが開くこと（`scripts/open.ts`）と、インストーラーが自分を置き換え、開かない版からは前の版に戻ること（`scripts/self-update.ts`）を確かめます（`open (<machine>)`）
- Actions の secret（macOS の署名と公証。gasho-daemon・gasho-hub・gasho-senju と同じもの。1 つでも無いと macOS の job が落ち、リリースは出ない）：`APPLE_DEVELOPER_ID_P12`・`APPLE_DEVELOPER_ID_PASSWORD`・`APPLE_TEAM_ID`・`APPLE_NOTARY_KEY`・`APPLE_NOTARY_KEY_ID`・`APPLE_NOTARY_ISSUER_ID`。中身は [docs/release.md の「macOS の署名と公証の secret」](docs/release.md#macos-の署名と公証の-secret)にあります
- Actions の変数：`INSTALLER_PRERELEASE`（`true` の間は pre-release として公開する）
- Windows のものは署名しません（Gasho.GPUI と同じ。[4rtofl/Gasho.Epic#998](https://github.com/4rtofl/Gasho.Epic/issues/998)）
- Beta のチャネルにだけ出します。Stable（Gasho.Epic の `stable.json`）には、まだ入れません

`release.yml` は main に入るまで手で流せないので、上の「必須のチェック」の下に書いたファイルを変えた PR では、試しとして流れます。3 つの OS で組んで詰め、本当のリリースと同じ確かめをして開き、Artifact `release` に置きます。権限は読むだけで、タグ・リリース・attestation を作らず、secret も使いません（`Gasho Installer.app` は使い捨ての証明書で署名し、公証しない）。

### 組織の管理者が行うこと

最初のリリースの前に、組織 4rtofl の管理者が、次を行います。

1. 組織の Actions の secret の `APPLE_*` の 6 つ（gasho-daemon・gasho-hub・gasho-senju の署名と公証に使っているもの）を、Gasho.Installer からも見えるようにする
2. GitHub App `gasho-release-cron-app`（`infra/release-trigger` の Worker が使う）の Repository access に、Gasho.Installer を足す

## 著作権とライセンスの表示

全てのファイルに、[REUSE](https://reuse.software/) の形で著作権とライセンスを書きます。CI の `fmt` が `reuse lint` で確かめ、表示の無いファイルがあると落ちます。

- ファイルを足したら、先頭に表示を入れます: `pipx run reuse==6.3.0 annotate --copyright 4rtofl --year <今年> --license MPL-2.0 <ファイル>`
- コメントを書けないファイル（JSON・lock ファイルなど）は、`REUSE.toml` に書きます
- 第三者が作ったものを入れるときは、元の著作者とライセンスで書き、そのライセンスの本文を `LICENSES/` に置きます（`pipx run reuse==6.3.0 download <SPDX の ID>`）
