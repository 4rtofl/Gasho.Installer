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
- `darwin-arm64`（macOS のランナーで clippy と test を流す。Draft の PR では流れない。下の「Draft の PR と macOS」）
- `windows-x64`（Windows のランナーで clippy と test を流す）
- `scripts`（リリースのスクリプト `scripts/*.ts` の試験と、シェルのスクリプトの構文）
- `epic-approved`（承認の要る Epic の sub PR を、その Epic の PR が承認されるまで main に入れない。[4rtofl/Gasho.Epic#894](https://github.com/4rtofl/Gasho.Epic/issues/894)）
  - 承認の要る Epic（Epic の bot が、その Epic の PR に承認を求めるもの）の sub PR では、Epic の PR が承認されるまで pending のままです。承認されると、Epic の bot が success にします
  - ほかの PR（承認の要らない Epic の sub PR、sub PR でない PR）には、Gasho.Epic の sub PR の bot（Gasho Triage の App。`.github/workflows/sub-pr-auto-merge.yml`）が、すぐ success を付けます
  - fork からの PR には付きません。fork からの PR は受け付けません（[Gasho.Epic の CONTRIBUTING.md](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md)）
  - 判定と付け方は、[Gasho.Epic の README の「sub PR の自動マージ」](https://github.com/4rtofl/Gasho.Epic/blob/main/README.md#承認の要る-epic-の-sub-prepic-approved)にあります

ほかに、プログラム（`src/`・`Cargo.toml`・`Cargo.lock`・`rust-toolchain.toml`）・`release.yml`・`scripts/`・`macos/scripts/` を変えた PR では、`release.yml` の試しが流れます（`native (<machine>)`・`pack`・`open (<machine>)`。下の「リリース」）。必須ではありませんが、`open (<machine>)` が落ちた PR は、その OS でウィンドウが開かないので、直してからマージします。

CI の `ael`（下の「AEL」）も、すべての PR と main への push で流れます。必須のチェックではありません（2 週の様子見のあとに、必須にするかを別の Issue で決める。[4rtofl/Gasho.Epic#1200](https://github.com/4rtofl/Gasho.Epic/issues/1200)）。

必須のチェックや、下の「手元で確かめる」のコマンドを変えたときは、このファイルを同じ PR で直します。[Gasho.Epic の CONTRIBUTING.md](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md) の必須のチェックの表も、同じ親の Issue の中で直します（[この決まりを変えるとき](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md#この決まりを変えるとき)）。

### Draft の PR と macOS

GitHub の macOS のランナーが足りないので、macOS の job（`darwin-arm64` と、`release.yml` の試しの `native (darwin-arm64)`・`open (darwin-arm64)`）は、Draft の PR では流れません。Draft を外すと、push し直さなくても、macOS を含むすべての job が流れます（[4rtofl/Gasho.Epic#1435](https://github.com/4rtofl/Gasho.Epic/issues/1435)）。Linux と Windows の job は、Draft でも流れます。

- Draft のあいだは、これらの名前のチェックは付きません。job を `if` で飛ばすと GitHub が成功と数えるので、matrix から外しています
- Draft の試しの Artifact `release` には、macOS のアーカイブが入りません。macOS のものが要るときは、Draft を外します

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

試す前にマージされたくないときは、Draft の PR（`gh pr create --draft`）で CI を回します。sub PR の自動マージは Draft を対象にしませんが、CI の `pull_request` は Draft でも走ります（macOS の job だけは、Draft を外したときに走ります）。手元でビルドするのは、利用者が頼んだときと、GitHub Actions が使えないときだけです。そのとき Linux で組むには、GPUI のために `sudo apt-get install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libfontconfig-dev libfreetype-dev`（Debian・Ubuntu）が要ります。

できたものが要るとき（画面を撮る、動きを確かめる）は、手元でビルドせず、PR の `release.yml` の試しの Artifact `release` を受け取ります（`gh run download <run> -R 4rtofl/Gasho.Installer -n release -D release`）。3 つの OS のアーカイブが入っています（Draft の PR では、macOS を除く 2 つ）。

## AEL

`.ael/` に、このリポジトリの設計を [AEL](https://ael.sh/docs/)（Agentic Engineering Language。[0xff-ai/ael](https://github.com/0xff-ai/ael) の v0.3.0）の KCL で書いています。CI の `ael` の job が、LLM を呼ばずに、構文木でコードと突き合わせます（[4rtofl/Gasho.Epic#1200](https://github.com/4rtofl/Gasho.Epic/issues/1200)）。

- `.ael/` の役割：主なコンポーネントとそのファイル（`impl.Bind` の `owns`）、禁じる依存（`forbids`）とその理由の Decision、いつも成り立つこと（Invariant）と、それを確かめる試験（`verified_by`）。確かめていないことは `impl.Gap` に書きます。`system.k` がコンポーネント、`intent.k` が Requirement・Invariant、`reasoning.k` が Decision です。文面は日本語で、ID・記号・glob は英語で書きます
- `.ael/` を変える PR は、人のレビューに回ります。親の `bump:*` を問わず、Epic の PR で、CODEOWNERS の `*` の行の人の Approve を待ちます（[Gasho.Epic の CONTRIBUTING.md](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md)）。CI の `ael check` に `--allow-spec-edit` を付けるのは、`.ael/` の変更を、それに合うコードと一緒に確かめるためで、受け入れたことにはなりません
- エージェントは、コードや `.ael/` を触る前に、スキル ael-understand（`.claude/skills/` と `.agents/skills/`）で読みます。コードを変えるときは ael-code、`.ael/` を変えるときは ael-edit に従います。禁じた依存を破るコードは、`.ael/` を曲げて通さず、PR で知らせます
- 手元の機械では `ael` を動かしません（入れるかは利用者が決める）。スキルの `ael map`・`ael contract` などは、`.ael/*.k` を読んで代え、確かめは CI に任せます。落ちたら `gh run view <run の ID> -R 4rtofl/Gasho.Installer --log-failed` で読んで直します
- 版は `.github/workflows/ci.yml` の `AEL_VERSION` の 1 か所にあります。job は、リリースの `ael-x86_64-unknown-linux-gnu.tar.gz` を `SHA256SUMS` で確かめてから使い、合わなければ落ちます
- PR では `ael diff --base HEAD^1 --fail-on-breaking HEAD`（base に `.ael/kcl.mod` が無い、初めて `.ael/` を入れる PR では、`--fail-on-breaking` を付けずに表示だけ）と `ael check --allow-spec-edit --incremental --base HEAD^1 --strict`、main への push では `ael check --strict` を流します。`HEAD^1` は、checkout した PR のマージのコミットの 1 つめの親で、そのマージを作ったときの base です。base のブランチの今の先端とは比べないので、CI を待つあいだに base が進んでも、結果は変わりません

### pins を受け取る

`code`・`verified_by` で記号に結ぶと、`.ael/ael.pins`（結んだ記号と試験のハッシュ）が要り、無いか古いと `ael check --strict` が落ちます。pins は `ael pin` でしか作れないので、`ael` の job の最後が、check が落ちても `ael pin` を流して、Artifact `ael-pins` に上げます。結び先（`.ael/` の `impl.Bind`）を足した・変えたときや、結んだ記号・試験を変えたときは、それを受け取ってコミットします。

```sh
gh run download <run の ID> -R 4rtofl/Gasho.Installer -n ael-pins -D "$TMPDIR/ael-pins"
diff "$TMPDIR/ael-pins/ael.pins" .ael/ael.pins   # 結び先が意図どおりかを読む
cp "$TMPDIR/ael-pins/ael.pins" .ael/ael.pins
```

届いたものと手元の差分を読み、意図しない記号や試験が増えた・変わったものが無いかを確かめてから、コミットします。結んだ試験を弱めた変更を、pins を作り直して通すことはしません。`.ael/ael.pins` の変更も `.ael/` の変更なので、人のレビューに回ります。

## リリース

リリースの決まり（Gasho.Epic の main の gitlink からだけ出すこと、版の系列）は [Gasho.Epic の CONTRIBUTING.md](https://github.com/4rtofl/Gasho.Epic/blob/main/CONTRIBUTING.md) に、動きの細かいところは [docs/release.md の「リリース」](docs/release.md#リリース)にあります。ここには、このリポジトリで要るものを書きます。

- タグ：`installer-v<版>`（例：`installer-v1.107.0`）。`scripts/release.ts` が gitlink のコミットに打ち、タグだけを push します。手で打たず、版も手で上げません
- 成果物：`gasho-installer-darwin-arm64.zip`（`Gasho Installer.app`）・`gasho-installer-linux-x64.tar.gz`（`gasho-installer`）・`gasho-installer-windows-x64.zip`（`gasho-installer.exe`）・`manifest.json`、それぞれの attestation
- 起動：4rtofl/Gasho.Epic の Worker（`infra/release-trigger`）が、15 分ごとに `release.yml` を `workflow_dispatch` で起動します（Gasho.Senju と同じ Cron）。手でも起動できます
- 公開の前に、3 つの OS のランナーで、展開して開き、ウィンドウが開くことを確かめます（`open (<machine>)`。`scripts/open.ts`）
- Actions の secret（macOS の署名と公証。gasho-daemon・gasho-hub・gasho-senju と同じもの。1 つでも無いと macOS の job が落ち、リリースは出ない）：`APPLE_DEVELOPER_ID_P12`・`APPLE_DEVELOPER_ID_PASSWORD`・`APPLE_TEAM_ID`・`APPLE_NOTARY_KEY`・`APPLE_NOTARY_KEY_ID`・`APPLE_NOTARY_ISSUER_ID`。中身は [docs/release.md の「macOS の署名と公証の secret」](docs/release.md#macos-の署名と公証の-secret)にあります
- Actions の変数：`INSTALLER_PRERELEASE`（`true` の間は pre-release として公開する）
- Windows のものは署名しません（Gasho.GPUI と同じ。[4rtofl/Gasho.Epic#998](https://github.com/4rtofl/Gasho.Epic/issues/998)）
- Beta のチャネルにだけ出します。Stable（Gasho.Epic の `stable.json`）には、まだ入れません

`release.yml` は main に入るまで手で流せないので、上の「必須のチェック」の下に書いたファイルを変えた PR では、試しとして流れます。3 つの OS で組んで詰め、本当のリリースと同じ確かめをして開き、Artifact `release` に置きます（Draft の PR では、macOS を除く 2 つの OS）。権限は読むだけで、タグ・リリース・attestation を作らず、secret も使いません（`Gasho Installer.app` は使い捨ての証明書で署名し、公証しない）。

### 組織の管理者が行うこと

最初のリリースの前に、組織 4rtofl の管理者が、次を行います。

1. 組織の Actions の secret の `APPLE_*` の 6 つ（gasho-daemon・gasho-hub・gasho-senju の署名と公証に使っているもの）を、Gasho.Installer からも見えるようにする
2. GitHub App `gasho-release-cron-app`（`infra/release-trigger` の Worker が使う）の Repository access に、Gasho.Installer を足す

## 著作権とライセンスの表示

全てのファイルに、[REUSE](https://reuse.software/) の形で著作権とライセンスを書きます。CI の `fmt` が `reuse lint` で確かめ、表示の無いファイルがあると落ちます。

- ファイルを足したら、先頭に表示を入れます: `pipx run reuse==6.3.0 annotate --copyright 4rtofl --year <今年> --license MPL-2.0 <ファイル>`
- コメントを書けないファイル（JSON・lock ファイルなど）は、`REUSE.toml` に書きます
- 第三者が作ったものを入れるときは、元の著作者とライセンスで書き、そのライセンスの本文を `LICENSES/` に置きます（`pipx run reuse==6.3.0 download <SPDX の ID>`）
