# kawaiiplayer2

かわいい音楽プレイヤー。ネイティブ UI と libmpv を組み合わせた Windows 向けアプリケーション。

**Rust · GPUI · libmpv**

[公式サイト / Web](https://kawaiiplayer2.mashiro3.com/)

---

spec.md の M1〜M3 (音楽プレイヤー) を実装したもの。Rust + GPUI (gpui-kit 0.12) + libmpv。

## フォルダ

| フォルダ | 中身 |
| --- | --- |
| `dev/` | アプリ本体 (Rust のワークスペース、`assets/`、`vendor/mpv/`、仕様書 `spec.md`、キャラクター画像、参考スクリーンショット) |
| `setup/` | 配布用の自作インストーラー (Rust + macroquad)。`pwsh setup/build.ps1` で `setup/out/` に作る |
| `fonts/` | フォントの配布元ファイル (LINE Seed JP / KR / TW)。使うものは `dev/assets/fonts/` にコピー済み |
| `web/` | 紹介ページ (Astro。bun と Cloudflare Pages) → `web/README.md` |

## 実行 (`dev/` で)

```
cd dev
cargo run            # nightly が必要 (rust-toolchain.toml で固定)
cargo test --workspace
```

- `vendor/mpv/libmpv-2.dll` (shinchiro ビルド 2026-11-11) を実行時に動的ロードする。配布時は exe の隣に置く。
- キャラクター画像は `assets/` から読み込む (exe の隣、または開発時はリポジトリ直下)。
- 設定: `%APPDATA%\mplayer\config.toml` / DB・キャッシュ・ログ: `%LOCALAPPDATA%\mplayer\`

## 構成

| crate | 役割 |
|---|---|
| `crates/core` | モデル、キュー、設定、テーマ(JSON)、M3U、パス |
| `crates/player` | libmpv を `libloading` で動的に呼ぶラッパー |
| `crates/library` | SQLite、lofty によるタグ解析、スキャン、検索 |
| `crates/app` | GPUI の UI (`state.rs` が状態、`view.rs`/`pages.rs`/`menu.rs`/`settings_page.rs` が描画) |

## 開発用の環境変数

- `KP_DEV_AUTOPLAY=1` 起動直後に先頭の曲を再生
- `KP_DEV_PAGE=albums|artists|queue|settings|favorites` 起動時のページ
- `KP_LIBMPV=<path>` libmpv-2.dll の場所を指定

## 映像の出し方 (spec 7.4)

方式 B (フレーム転送) を採用。libmpv のソフトウェア描画 API で UI の表示サイズ (最大約 210 万画素) に描かせ、BGRA のフレームを GPUI の画像として描く。1080p60 の実ファイルで 1 コア前後の CPU 使用率でコマ落ちなく再生できた (hwdec=auto-copy)。字幕もフレームに焼き込まれるので、操作 UI を映像の上に重ねられる。

## 未実装

ポータブル版の配布物作成。

## 同梱フォント

`dev/assets/fonts/` に LINE Seed JP (日本語・英数字・ヨーロッパの言語)、LINE Seed KR (韓国語)、LINE Seed TW (繁体字)、Noto Sans SC (簡体字。LINE Seed に簡体字が無いため) を同梱しています (すべて SIL Open Font License 1.1。`OFL-LINESeedJP.txt`、`OFL-LINESeedKR.txt`、`OFL-LINESeedTW.txt`、`OFL.txt`)。使う言語のフォントだけを起動時に読み込みます。

## インストーラーを作る

```
pwsh setup/build.ps1
```

`setup/out/kawaiiplayer2-setup-<版>.exe` ができる。アプリの release ビルド → `payload.zip` → インストーラーの順に作る。

- 見た目はアプリと同じ (ライト/ダーク、角丸)。言語は本体と同じ 9 言語 (日本語・English・簡体字・繁體中文・한국어・Deutsch・Français・Italiano・Español)
- 既定のインストール先は `%LOCALAPPDATA%\Programs\mashiro3\kawaiiplayer2` (管理者権限なし)。「このPCの全員」では `C:\Program Files\mashiro3\kawaiiplayer2`
- 試験用の引数: `--silent --dir <場所> --no-register --no-desktop --lang <コード>`
- 利用規約の本文は `setup/terms/ja.txt` (日本語) と `setup/terms/en.txt` (その他の言語は英語を表示)。書き換えて、ビルドし直すと反映される。**いまの文面は下書き** (公開前に、内容を確認すること)
