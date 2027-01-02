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
  <strong>Gasho Installer の新しい版は出ません。これからは Gasho Canary を使います。</strong>
</p>

<p align="center">
  <sub><strong>日本語</strong> · <a href="./README.en.md">English</a></sub>
</p>

<p align="center">
  <a href="https://gasho.app/download/"><strong>Gasho Canary をダウンロード</strong></a> ·
  <a href="https://gasho.app/docs/">ドキュメント</a> ·
  <a href="https://gasho.app">公式サイト</a> ·
  <a href="https://github.com/4rtofl/Gasho.Epic/issues">Issues</a>
</p>

**Gasho Installer** は、[Gasho](https://github.com/4rtofl/Gasho.GPUI) を手元のパソコンと SSH 先のマシンに入れるためのアプリでした。同じことが Gasho Canary の中でできるようになったので、終わりにしました。

## はじめて使うとき

[ダウンロードのページ](https://gasho.app/download/)から Gasho Canary を入れて開きます。セットアップは、アプリの中で進みます。

- **このパソコンだけで使う：** クイックセットアップを選びます
- **SSH でつながるマシンでエージェントを動かす：** サーバーセットアップを選びます

## Gasho Installer で入れたとき

入れたアプリ・`gasho-hub`・`gasho-daemon` は、そのまま使えます。入れ直す必要はありません。

- マシンの追加と更新は、Gasho Canary で行います
- Gasho Installer を前に使ったパソコンでは、ダッシュボードが今までどおり開き、更新もできます
- 配布済みの版は [GitHub Releases](https://github.com/4rtofl/Gasho.Installer/releases) に残します

## 開発の資料

- 動きの細かいところ・コードの構成：[docs/development.md](./docs/development.md)
- 貢献のルール・CI チェック：[CONTRIBUTING.md](./CONTRIBUTING.md)
- リリース・署名・公証：[docs/release.md](./docs/release.md)

不具合の報告と要望は [4rtofl/Gasho.Epic](https://github.com/4rtofl/Gasho.Epic/issues) で受け付けています。

## ライセンス

[Mozilla Public License 2.0 (MPL-2.0)](./LICENSE) で公開しています。ロゴなど第三者の素材のライセンスは [`REUSE.toml`](./REUSE.toml) と [`LICENSES/`](./LICENSES/) を参照してください。
