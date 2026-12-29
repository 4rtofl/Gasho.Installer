<!--
SPDX-FileCopyrightText: 2026 4rtofl

SPDX-License-Identifier: MPL-2.0
-->

<p align="center">
  <a href="https://gasho.app">
    <img src="./assets/readme/logo.svg" width="76" height="76" alt="Gasho ロゴ" />
  </a>
</p>

<h1 align="center">Gasho Installer</h1>

<p align="center">
  <strong>手元のパソコンと SSH 先のマシンに Gasho を導入し、バージョンをまとめて管理する GUI インストーラー</strong>
</p>

<p align="center">
  <a href="https://github.com/4rtofl/Gasho.Installer/releases"><img src="https://img.shields.io/github/v/release/4rtofl/Gasho.Installer?label=release&color=08C" alt="最新リリース" /></a>
  <img src="https://img.shields.io/badge/license-MPL--2.0-08C" alt="License: MPL-2.0" />
  <img src="https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-4493F8" alt="対応 OS: macOS, Windows, Linux" />
  <a href="https://github.com/4rtofl/Gasho.Installer"><img src="https://img.shields.io/github/stars/4rtofl/Gasho.Installer?style=flat&label=%E2%98%85&color=08C" alt="GitHub stars" /></a>
</p>

<p align="center">
  <sub><strong>日本語</strong> · <a href="./README.en.md">English</a></sub>
</p>

<p align="center">
  <a href="#ダウンロード"><strong>ダウンロード</strong></a> ·
  <a href="https://gasho.app/docs/">ドキュメント</a> ·
  <a href="https://gasho.app">公式サイト</a> ·
  <a href="https://github.com/4rtofl/Gasho.Epic/issues">Issues</a>
</p>

<p align="center">
  <img src="./assets/readme/hero.webp" width="100%" alt="Gasho Installer のダッシュボードで、3 台のマシンに入っている Hub・Daemon・Desktop アプリ・Senju・Claude Code のバージョンを一覧しているイメージ" />
  <br />
  <sub>画面はイメージです。実際の表示とは異なります。</sub>
</p>

**Gasho Installer** は、AI コーディングエージェントを並行して動かすアプリ [Gasho](https://github.com/4rtofl/Gasho.GPUI) を導入するためのデスクトップアプリです。手元のパソコンにはアプリを、手元のパソコンか SSH でつながるマシンにはサーバー（`gasho-hub`）と `gasho-daemon` を入れます。macOS・Windows・Linux で動作します。

> [!NOTE]
> 現在は Beta チャネルで配布しています。

## 主な特徴

- **4 つのステップで導入できる。** Daemon・Hub・Desktop・Senju の順に、画面の案内に沿って入れる先を選びます。
- **複数のマシンに 1 つの画面から入れられる。** `~/.ssh/config` と known_hosts から、接続したことのあるマシンを一覧に出します。
- **サーバーへの登録も済ませる。** `gasho-daemon`・アプリ・Senju は、導入時に自分の `gasho-hub` へ登録されます。登録コードを手で入力する必要はありません。
- **バージョンを一覧できる。** 導入後はダッシュボードが開き、マシンごとに入っているものとバージョンを表で確認できます。
- **まとめて更新できる。** 新しいバージョンを調べ、古いものを順に更新します。1 つが失敗しても、残りの更新は続きます。
- **Claude Code も導入できる。** Daemon のあるマシンに Claude Code を入れ、未ログインならログイン用のターミナルを開けます。

## ダウンロード

お使いの OS に合うファイルをダウンロードして展開します。過去のバージョンは [GitHub Releases](https://github.com/4rtofl/Gasho.Installer/releases) にあります。

| OS | ダウンロード | 備考 |
| --- | --- | --- |
| **macOS**（Apple シリコン） | [`gasho-installer-darwin-arm64.zip`](https://github.com/4rtofl/Gasho.Installer/releases/latest/download/gasho-installer-darwin-arm64.zip) | 署名・Apple 公証済み。`Gasho Installer.app` を「アプリケーション」フォルダに移してから開きます（移さずに開くと、インストーラーが自分を更新できません） |
| **Windows**（x64） | [`gasho-installer-windows-x64.zip`](https://github.com/4rtofl/Gasho.Installer/releases/latest/download/gasho-installer-windows-x64.zip) | `gasho-installer.exe` を開きます。署名していないため、初回は SmartScreen の警告が出ることがあります |
| **Linux**（x86_64） | [`gasho-installer-linux-x64.tar.gz`](https://github.com/4rtofl/Gasho.Installer/releases/latest/download/gasho-installer-linux-x64.tar.gz) | `gasho-installer` を開きます。Ubuntu 22.04 / Debian 12 以降（glibc 2.35 以降、X11・Wayland）に対応しています |

Linux で必要なライブラリは [docs/development.md の「入れ方」](./docs/development.md#入れ方)にあります。

## 使い方

### 事前準備：SSH の鍵で接続できるようにする

Daemon と Hub は、手元の Mac か Linux のパソコンか、SSH でつながる Mac か Linux のマシンに入れます。手元のパソコンだけに入れるなら、この準備は要りません。SSH でつながるマシンには、パソコンに入っている `ssh` コマンドで、ssh-agent と `~/.ssh/config` の鍵を使って接続します。パスワードは入力できません。

導入先のマシンには、先にターミナルから一度接続しておいてください。インストーラーで選べるのは、一度接続したことのあるマシンだけです。

```sh
ssh user@host
```

### はじめての導入

インストーラーを開き、次の順に進めます。

| ステップ | 入れるもの | 入れる先 |
| --- | --- | --- |
| **1. Daemon** | エージェントを制御する常駐プログラム `gasho-daemon` | 手元のパソコンか、SSH でつながる Mac か Linux（複数台可） |
| **2. Hub** | 各マシンの Daemon をまとめ、アプリからの接続を受けるサーバー `gasho-hub` | 手元のパソコンか、SSH でつながる Mac か Linux の 1 台 |
| **3. Desktop** | Gasho のデスクトップアプリ | インストーラーを開いているパソコン |
| **4. Senju**（Beta） | エージェントの求めに応じて画面を操作する常駐アプリ | 画面を操作させるマシン。入れずに完了することもできます |

「完了」を押すとダッシュボードが開きます。次回からは、起動するとダッシュボードが表示されます。

### ダッシュボードで管理する

- **導入。** まだ入っていないものは、表の「インストール」から入れます。「—」は、そのマシンには入れられないことを表します。
- **更新。**「更新を調べる」を押すと、新しいバージョンのあるものに「→ バージョン」が付きます。「n つを更新する」でまとめて更新します。デスクトップアプリが動いているときは、いったん閉じて更新し、開き直します。
- **マシンの追加。**「マシンを足す」から、一度 SSH で接続したことのあるマシンを追加します。

インストーラー自身は自動で更新されません。「更新を調べる」で新しいバージョンが見つかると、そのリリースのページを開くボタンが表示されます。

## ドキュメント

- [クイックスタート](https://gasho.app/docs/)：導入から最初の指示送信まで
- [アプリの基本操作](https://gasho.app/docs/usage/)：worktree・確認応答・ショートカット
- [仕組み・プライバシー](https://gasho.app/how-it-works/)：データの流れとセルフホスト構成
- [よくある質問](https://gasho.app/faq/) / [トラブルシューティング](https://gasho.app/docs/troubleshooting/)

## 開発・コントリビュート

Gasho はポリレポ構成です。Issue の管理と全リポジトリ共通の決まりは [4rtofl/Gasho.Epic](https://github.com/4rtofl/Gasho.Epic) にあります。

- 貢献のルール・CI チェック：[CONTRIBUTING.md](./CONTRIBUTING.md)
- 導入と更新の詳しい動き・設定の保存先・コードの構成：[docs/development.md](./docs/development.md)
- リリース・署名・公証の運用：[docs/release.md](./docs/release.md)

## ライセンス

[Mozilla Public License 2.0 (MPL-2.0)](./LICENSE) で公開しています。ロゴなど第三者の素材のライセンスは [`REUSE.toml`](./REUSE.toml) と [`LICENSES/`](./LICENSES/) を参照してください。
