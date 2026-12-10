<p align="center">
  <img src="../media/logo.png" alt="IE Recomp" width="140">
</p>

<h1 align="center">Inazuma Eleven Recomp</h1>

<h3 align="center">イナズマイレブンを、PC でネイティブに。</h3>
<p align="center">あなた自身のカートリッジから、DS のゲームを PC 向けに再構築。よりくっきり、よりなめらかに、改造もできます。</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><b>ダウンロード</b></a> ·
  <a href="https://github.com/NassCT/ie-recomp-engine"><b>エンジンのソースコード</b></a> ·
  <a href="#遊び方">遊び方</a> · <a href="#ランチャー">ランチャー</a> · <a href="#ダウンロード">ダウンロード</a> · <a href="#ie-recomp-の特長">IE Recomp の特長</a> ·
  <a href="../player-guide.ja.md">ガイド</a> · <a href="../faq.ja.md">FAQ</a> ·
  <a href="https://github.com/NassCT/ie-recomp/issues/new">問題を報告</a> ·
  <a href="#ソースからビルド">ビルド</a> · <a href="#ie-recomp-を応援する">応援</a> · <a href="https://discord.gg/f9UvJyygQt">Discord</a> · <a href="#クレジット">クレジット</a>
</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><img src="../../assets/badges/download.svg" alt="IE Recomp をダウンロード"></a>
  <img src="../../assets/badges/windows-10-11-0078d4.svg" alt="Windows 10 と 11">
  <img src="../../assets/badges/game-inazuma-eleven-2-fr-ff8a00.svg" alt="Inazuma Eleven 2 フランス版">
  <a href="https://discord.gg/f9UvJyygQt"><img src="../../assets/badges/discord-join-5865f2.svg" alt="Discord サーバーに参加"></a>
  <a href="https://decompbuddy.com/games/inazuma-eleven-ie-recomp-nintendo-ds"><img src="https://decompbuddy.com/badge.svg" alt="Decomp Buddy に掲載"></a>
</p>

<p align="center"><sub><a href="../../README.md">English</a> · <a href="README.fr.md">Français</a> · <a href="README.it.md">Italiano</a> · <b>日本語</b></sub></p>

> 新しい翻訳のため、見直しを歓迎します。日本語ネイティブの方からの修正（Issue または Pull Request）をお待ちしています。内容に迷ったときは[英語版](../../README.md)が基準です。

**無料、アカウント不要、ゲームファイルのダウンロードなし。** 自分のカートリッジをランチャーに渡すと、数分で PC 用のゲームを構築します。その後はゲームの拠点として、セーブ、MOD、エディター、実績、スクリーンショット、操作設定、音楽を、日本語、英語、フランス語、イタリア語で使えます。

<p align="center">
  <img src="../media/launcher-home.webp" width="900" alt="IE Recomp ランチャー: つづきからボタンと選択中のセーブがあるホーム画面">
  <br><sub>やめたところから再開。（ランチャーのサンプルデータ。ゲームの画像は含みません。）</sub>
</p>

## 遊び方

**必要なもの**: 自分で吸い出した DS カートリッジの `.nds` ファイル（zip でも可）。IE Recomp にはゲームのファイルは含まれず、ダウンロードもされません。ランチャーは次のカートリッジを認識します。地域ごとに別のバージョンとして専用のファイルを持つので、複数を並べて保存できます（FR、EU、IT、JP のバッジで、遊んでいるものがわかります）。

| ゲーム | カートリッジ | 地域 | 言語 | コード |
| --- | --- | --- | --- | --- |
| *Inazuma Eleven* | *Inazuma Eleven* | FR | Français | `YEEF` |
| *Inazuma Eleven* | *Inazuma Eleven* | EU | English | `YEEP` |
| *Inazuma Eleven* | *Inazuma Eleven* | IT | Italiano | `YEEI` |
| *Inazuma Eleven* | *イナズマイレブン* | JP | 日本語 | `YEEJ`（認識しますが、まだ対応していません） |
| *Inazuma Eleven 2* | *Tempête de Feu* | FR | Français | `BEEF` |
| *Inazuma Eleven 2* | *Tempête de Glace* | FR | Français | `BEBF` |
| *Inazuma Eleven 2* | *Firestorm* | EU | English | `BEEP` |
| *Inazuma Eleven 2* | *Blizzard* | EU | English | `BEBP` |

フランス版のカートリッジは完全に対応しています。ほかのカートリッジはすでに認識・保存でき、ゲームキットがその地域を構築できるようになりしだいプレイできます（ゲームメニューに「ゲームキット待ち」と表示され、アップデート後にランチャーが自動で構築します）。セーブエディターとエディターは、形式の確認が済むまで読み取り専用です。

1. **ランチャーを入手**: [リリースページ](https://github.com/NassCT/ie-recomp/releases/latest)から（どのファイルかは[ダウンロード](#ダウンロード)を参照）、またはゲームカタログから（[ゲームカタログ](#ゲームカタログ)を参照）。
2. **起動する。** ファイルに署名がないため、Windows が「Windows によって PC が保護されました」と表示することがあります。「詳細情報」をクリックしてから「実行」をクリックしてください。管理者権限は不要です。ゲームキットがまだない場合、ランチャーが先にダウンロードします（数 MB）。アーカイブ版にはすでに入っています。
3. **カートリッジを渡す**: `.nds` ファイルをウィンドウにドラッグするか、「カートリッジを選択」をクリックします。ランチャーはファイルをチェックし（サイズと SHA-1）、自分のフォルダーにコピーして、PC 用のゲームを構築します。元のファイルはそのまま残ります。初回は数分かかります。Windows ではランチャーがコンパイラーを一度だけダウンロードし（約 190 MB）、Linux ではシステムの C++ コンパイラー（`g++` または `clang++`）を使います。
4. **遊ぶ**: 「はじめから」「つづきから」、または DS やエミュレーターのセーブ（`.sav`）をインポートします。

ゲーム、バージョン、地域ごとに専用のセーブ、設定、MOD、スクリーンショットがあり、上部の**ゲーム**メニューで切り替えます。同じゲームのヨーロッパ版とイタリア版のカートリッジは互いのセーブを読み込めます。

## ランチャー

| | |
| --- | --- |
| 🏠 **ホーム** | 最後のセーブをワンクリックで再開、または新しいセーブファイルで最初から始めます。選択中のセーブの章、チーム、レベル、プレイ時間を表示します。`backgrounds/` に画像を置くと背景になります。**Ctrl K** でランチャー全体（ページ、設定、セーブ、操作）を検索できます。 |
| 💾 **セーブ** | バージョンのすべてのセーブを、レベル、メンバー、時間、章、実績とともに表示。並べ替え、インポート、複製、名前の変更、エクスポート、削除ができます（削除したセーブは元に戻せます）。クイックセーブ（ステートセーブ）を画像と場所つきで表示します。毎回プレイ前にセーブのバックアップを作成します。 |
| ✏️ **セーブエディター** | IE2 のセーブのイナズマポイントと友情ポイント、アイテムの個数、選手のレベルを、安全とわかっている項目だけで変更します。すべての値をチェックし、セーブのチェックサムを再計算し、バックアップを残します（「以前のバージョンに戻す」）。 |
| 🏆 **実績** | セーブごとに、解除済み、進行中、未解除を進行状況とともに表示。 |
| 🖼️ **ギャラリー** | ゲーム中のスクリーンショット（F12）: 拡大表示、前へ・次へ、バージョンで絞り込み、クリップボードへのコピー、削除と復元。 |
| 🧩 **MOD** | フォルダーまたは `.zip` からインストール、オン・オフ、オプションの設定、読み込み順の指定（競合も表示）。HD テキストと HD テクスチャはゲームに付属し、ゲームのテキストの翻訳も MOD です。 |
| 🛠️ **エディター** | 選手、必殺技、チーム、ユニフォーム、ストーリーの試合、アイテム、ショップを、あなたのカートリッジから読み込み、共有できる MOD として保存します。 |
| ⚙️ **設定** | ボタンアイコン（Xbox、PlayStation、Nintendo、キーボード）、バックアップ、ランチャーとゲームのテキストの言語、プレイ中のランチャーの動作、アップデート、フォルダー、Discord、クレジット。 |
| 🎮 **操作** | 設定 › 操作では、開いた DS の各ボタンの横に、割り当てられたキーやコントローラーのボタンを表示します。クリックして新しいキーを押すだけです。早送り、巻き戻し、クイックセーブとクイックロード、スクリーンショット、フルスクリーンなどのショートカットも、キーボードとコントローラーの両方で設定できます。ゲームのポーズメニューも同じ設定を読み込みます。 |
| 🎵 **音楽** | 音楽ボタンで、カートリッジを渡した各ゲーム（*Inazuma Eleven 2* と *Inazuma Eleven*、ゲームごとにまとめて表示）のメインテーマ、オープニング、エンディングを、あなたのカートリッジからデコードして再生します。キュー、シャッフル、リピート、音量。ゲーム中は鳴りません。 |
| 💬 **Discord** | プロフィールにプレイ中であることを表示し、章、場所、試合のスコアも表示します。 |
| ⌨️ **キーボードとコントローラー** | ランチャー全体を、矢印キーまたは十字ボタン、Enter（A）、Esc（B）、Q / E（LB / RB）で操作できます。 |

<p align="center">
  <img src="../media/launcher-saves.webp" width="440" alt="セーブタブ: セーブの一覧と、レベル、メンバー、時間、実績を表示した選択中のセーブ">
  &nbsp;
  <img src="../media/launcher-editor.webp" width="440" alt="エディタータブ: 名前、ポジション、属性、能力値を表示した選手">
  <br><sub>セーブとエディター。ランチャーのサンプルデータで表示しており、ゲームの画像は含みません。</sub>
</p>

ゲーム本体では: 最大 ×8 の 3D、なめらかなテクスチャ、60 fps の 3D（試作）、FSR 1 と SMAA、16:9 のワイド表示または上下表示、キーボードとゲームパッド、早送り、巻き戻し、ステートセーブ。すべてゲームのポーズメニュー（Esc）で設定します。

## ダウンロード

[リリースページ](https://github.com/NassCT/ie-recomp/releases/latest)の各ランチャーリリースには次のファイルがあります。ランチャーがダウンロードするファイルはすべて、使う前にリリースの SHA-256 チェックサムで確認されます。

| ファイル | 内容 | アップデート |
| --- | --- | --- |
| `IE-Recomp-Launcher-<バージョン>-Windows-x64-Setup.exe` | **インストーラー**（Windows、推奨）: スタートメニューに登録、アンインストーラー付き | **自動更新**: ランチャーとゲームキットを**アップデート**のワンクリックで |
| `IE-Recomp-Launcher-<バージョン>-Windows-x64-Portable.exe` | **ポータブル**の単一ファイル: ランチャーのみ、インストール不要 | **自動更新なし**: 新しいバージョンはリリースページからダウンロード |
| `IE-Recomp-<バージョン>-Windows-x64.zip` | ポータブルアーカイブ: `IE-Recomp.exe`、ゲームキット（`sdk/`）、`recomplauncher.json`。好きな場所に展開 | 自動更新なし（ゲームカタログが更新） |
| `IE-Recomp-<バージョン>-Linux-x64.AppImage` | Linux 用、ポータブル、ゲームキット入り | 自動更新なし（ゲームカタログが更新） |
| `IE-Recomp-<バージョン>-Linux-x64.tar.xz` | 同じものをフォルダーで: `AppRun` を起動 | 自動更新なし |
| `IE-Recomp-Launcher-<バージョン>-SHA256.txt` | 上記ファイルのチェックサム | |

**ポータブル版は自動で更新されません。** 新しいバージョンの確認もしません。設定 › アップデートに「ポータブル版: アップデートはオフです」と表示され、リリースページへのボタンがあります。ファイル名に `-Portable` を含むとき、横に `portable`（または `portable.txt`）というファイルがあるとき、上記のアーカイブのいずれか（横に `recomplauncher.json` か `sdk/` がある）のとき、または Windows でインストーラーからインストールされていないとき（横に `uninstall.exe` がない）、そのコピーはポータブル版として扱われます。自動で更新されるのはインストーラー版だけです。自動確認は設定 › ランチャーでオフにできます。

### ゲームカタログ

**[Quiver Launcher](https://quiverlauncher.com)** と **[RecompLauncher](https://recomplauncher.com)** は再コンパイル作品をインストールし、最新の状態に保ちます（IE Recomp は両方に申請中です）。ポータブルアーカイブをインストールし、`recomplauncher.json`（3つのゲーム、各地域のカートリッジ、下記のコマンド）を読み込み、カートリッジを求め、ゲームを一度構築してから起動します。この方法でインストールした IE Recomp は自分で更新することはなく、すべて（設定、セーブ、MOD、スクリーンショット、ログ、コピーしたカートリッジ、構築したゲーム）をカタログのデータフォルダーに保存します。どのカタログが管理しているかは設定 › アップデートに表示されます。

同じプログラムでコマンドラインからも実行できます:

```bash
IE-Recomp --prepare --data <dir> --ie2firestorm=<cartridge.nds or .zip> [--ie2blizzard=…] [--ie1=…] [--dry-run]
IE-Recomp --play --data <dir> [--game=ie2firestorm|ie2blizzard|ie1]
IE-Recomp --help
```

`--ie2firestorm`、`--ie2blizzard`、`--ie1` は、そのゲームのどの地域のカートリッジも受け付けます（ヘッダーで判別します）。複数の地域を残すため、それぞれに専用のオプションもあります（`--ie2firestorm-en`、`--ie2blizzard-en`、`--ie1en`、`--ie1it`）。`--prepare` はウィンドウなしでゲームを構築して進行状況を出力し、`--play` は選んだバージョンを最後のセーブで起動してゲームの終了コードを返します。詳細: [docs/development.md](../development.md#game-catalogs-quiver-launcher-recomplauncher)（英語）。

## IE Recomp の特長

DS 本体やエミュレーターと比べて:

| | ニンテンドーDS | エミュレーター | **IE Recomp** |
| --- | --- | --- | --- |
| 動作のしくみ | 本体 | プログラムが CPU を含む DS 全体を模倣 | **ゲーム自身のコードを PC 向けに変換** |
| 画質 | 1画面 256 × 192 | エミュレーター次第 | **最大 ×8 の 3D、なめらかなテクスチャ、60 fps の 3D（試作）、FSR 1、SMAA** |
| 画面 | 上下に2画面 | 多くは左右または上下 | **16:9 ワイドまたは上下、下画面を拡大** |
| セーブ | ゲーム内 | ゲーム内、ステートセーブ | **ゲーム内、ステートセーブ、巻き戻し、毎回プレイ前のバックアップ、セーブエディター** |
| MOD と翻訳 | — | ファイルを手作業でパッチ | **MOD タブ、HD テキスト、HD テクスチャ、ゲームのテキストの翻訳** |
| ゲームの改造 | — | ハックツール | **内蔵エディター: 選手、必殺技、チーム、試合、アイテム、ショップ** |
| Discord | — | せいぜい「プレイ中」 | **章、場所、試合のスコア** |
| アップデート | — | 手作業 | **インストーラーならワンクリック、全ファイルを確認** |
| ゲームの入手 | 自分のカートリッジ | 自分で用意するファイル | **自分のカートリッジから PC 上で構築。何もダウンロードしません** |

## 開発状況

| ゲーム | バージョン | 状態 |
| --- | --- | --- |
| **Inazuma Eleven 2: Fire Storm** | フランス版（`BEEF`） | ✅ プレイ可能。変更のたびに、自動テストがストーリーを最初から第2章までプレイします。 |
| **Inazuma Eleven 2: Blizzard** | フランス版（`BEBF`） | ✅ プレイ可能（Fire Storm と同じゲームコード）。 |
| **Inazuma Eleven** | フランス版（`YEEF`） | 🧪 IE2 と同じように認識・準備され、専用のセーブ、設定、MOD、画像があります。ゲームキット 0.1.60 以降が必要です。セーブエディターは IE1 のセーブにまだ対応していません。 |
| **Inazuma Eleven 2: Firestorm、Blizzard** | ヨーロッパ版（`BEEP`、`BEBP`） | 🧪 認識・保存済み。ゲームキットがヨーロッパ版を構築できるようになればプレイ可能。エディターは読み取り専用。 |
| **Inazuma Eleven** | ヨーロッパ版、イタリア版（`YEEP`、`YEEI`） | 🧪 認識・保存済み。ゲームキットが各地域を構築できるようになればプレイ可能。エディターは読み取り専用。 |
| **Inazuma Eleven** | 日本版（`YEEJ`） | ⛔ 認識はしますが、まだ対応していません。ランチャーはその旨を表示し、保存しません。 |
| ほかの *イナズマイレブン* シリーズ | | 🔜 今後 |

| システム | 状態 |
| --- | --- |
| **Windows 10 / 11** | ✅ インストーラー、ポータブル単一ファイル、ポータブルアーカイブ |
| **Linux** | 🧪 AppImage とアーカイブ（まだ試したプレイヤーは多くありません） |
| **macOS** | 🔜 今後 |

バグを見つけたら、何をしていたかと、できればスクリーンショットを添えて[報告](https://github.com/NassCT/ie-recomp/issues/new)するか、[Discord](https://discord.gg/f9UvJyygQt) で教えてください。

## しくみ

DS のゲームは**静的再コンパイル**されます。各関数が ARM コードから C++ に一度だけ変換され、ランチャーがあなたの PC でコンパイルします。ゲームがやりとりする DS の部分（画面、2D と 3D、サウンド、タッチスクリーン、セーブ）はエンジン内で再構築され、高解像度、フィルター、MOD など DS にはできないことが加わります。

**ゲームがダウンロードされることはありません。** あなたのカートリッジから、あなたの PC 上で構築されます。このリポジトリには ROM もセーブも含まれず、ランチャーに表示されるゲームの画像、アイコン、音楽はあなた自身のカートリッジから読み込まれます。エンジンは別のプロジェクトで、コンパイル済みの**ゲームキット**（変換ツールとランタイムのみ、ゲームデータなし）がこのリポジトリのリリースで公開されています。

## 言語

ランチャーは**英語**、**フランス語**、**イタリア語**、**日本語**に対応しています。対応カートリッジの言語はすべて、このプロジェクトの正式な言語です。初回起動時は、システムの言語がこれらのいずれかならその言語を、そうでなければ英語を使います。設定 › 言語で変更できます（ゲームのポーズメニューも変わります。イタリア語と日本語は次のゲームキットで対応し、それより古いキットでは英語で表示されます）。ゲーム本編のテキストはカートリッジの言語のままで、翻訳 MOD で変更できます。イタリア語と日本語の翻訳は新しいため、ネイティブスピーカーの方からの修正（Issue または Pull Request）を歓迎します。

プログラミングの知識がなくても、誰でもランチャーに言語を追加できます。`src/i18n/locales/en.json` をコピーして翻訳し、`npm run check-i18n` で確認してください（[手順](../adding-a-language.md)、英語）。次の候補はドイツ語とスペイン語で、まだカタログはありません。

## ソースからビルド

ランチャーは [Tauri 2](https://tauri.app)（Rust）と React、TypeScript で作られています。[Node.js](https://nodejs.org) 20 以降と [Rust](https://rustup.rs) が必要です。Linux では Tauri のライブラリ（`libwebkit2gtk-4.1-dev`、`libsoup-3.0-dev`、`librsvg2-dev`）も必要です。

```bash
npm install
npm run tauri dev                  # the launcher window, in development
npm run dev                        # only the interface, in the browser, with sample data (http://localhost:1420)
npm test                           # translations and TypeScript types
cd src-tauri && cargo test --lib   # the Rust side (saves, preparation, updates, music…)
npm run build                      # the production interface (dist/)
npm run tauri build                # the full application (and its installer on Windows)
```

`IE_RECOMP_DIR=<フォルダー>` ですべてを1つのフォルダーにまとめ、`IE_RECOMP_DEV_KIT=<キットの .zip またはフォルダー>` で自分でビルドしたゲームキットを試せます。フォルダー、環境変数、リリースの手順、コードの構成: [docs/development.md](../development.md)（英語）。貢献: [CONTRIBUTING.md](../../CONTRIBUTING.md)。

## ヘルプ

[プレイヤーガイド](../player-guide.ja.md)（[English](../player-guide.md)、[français](../player-guide.fr.md)、[italiano](../player-guide.it.md)） · [FAQ](../faq.ja.md)（[English](../faq.md)、[français](../faq.fr.md)、[italiano](../faq.it.md)） · [操作](../player-guide.ja.md#操作) · [困ったときは](../player-guide.ja.md#困ったときは) · [言語を追加](../adding-a-language.md) · [開発](../development.md) · [バグを報告](https://github.com/NassCT/ie-recomp/issues/new) · [Discord](https://discord.gg/f9UvJyygQt)

<details>
<summary><b>ファイルの保存場所</b></summary>

データはランチャーとは別に保存されるので、再インストールしても失われません。

| 内容 | Windows | Linux |
|---|---|---|
| 設定、`saves/`、`mods/`、`backups/`、`logs/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| スクリーンショット | `ピクチャ\IE Recomp` | `~/Pictures/IE Recomp` |
| コピーしたカートリッジ、キット、準備済みのゲーム | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

設定 › フォルダーからそれぞれを開けます。Quiver Launcher や RecompLauncher からインストールした場合は、すべてそのカタログのゲーム用データフォルダー（`recompdata`）にあり、キットはアーカイブに入っているものを使います。

アンインストール（インストーラー版）: Windows の設定、アプリ、「Inazuma Eleven Recomp」、アンインストール。ポータブル版: ファイルを削除します。セーブ、設定、スクリーンショットは残ります。

</details>

## IE Recomp を応援する

**IE Recomp は無料で、空き時間に作られています。** 寄付はプロジェクトの継続と、シリーズのほかの作品を PC に届ける助けになります。リンクは[英語版](../../README.md#support-ie-recomp)にあります。

お金をかけなくても、このリポジトリへの ⭐、バグ報告、翻訳も同じくらい助けになります。**[Discord](https://discord.gg/f9UvJyygQt)** にも気軽にどうぞ。

## クレジット

- 再コンパイルは matheus2x による [ie3ogre-nds-recomp](https://github.com/matheus2x/ie3ogre-nds-recomp)（MIT ライセンス）から始まり、[ds-decomp](https://github.com/AetiasHax/ds-decomp)（`dsd`）を使っています。
- [SDL 3](https://libsdl.org)、[Dear ImGui](https://github.com/ocornut/imgui)、AMD FidelityFX FSR 1、SMAA、[Tauri](https://tauri.app)、React。フォント: Kanit と Barlow Semi Condensed（SIL Open Font Licence）。ライセンスの全文はゲームキットの `licenses/` フォルダーにあります。

## ライセンス

ランチャーのコードは [MIT ライセンス](../../LICENSE)です。*イナズマイレブン* は株式会社レベルファイブに帰属します。ランチャーが表示するゲームの画像、アイコン、音楽はプレイヤー自身のカートリッジから読み込まれ、`src/assets/backgrounds/` の炎と氷の背景にはレベルファイブのキャラクターとロゴが描かれています。これらはいずれもこのライセンスの対象外です。

<sub>*イナズマイレブン* はレベルファイブのシリーズです。IE Recomp は非公式のファンプロジェクトであり、レベルファイブおよび任天堂とは関係ありません。ゲームのデータは一切提供しません。自分のカートリッジが必要です。</sub>
