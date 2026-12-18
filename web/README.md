# kawaiiplayer2 紹介ページ

Astro (静的出力) と素の CSS で作った、9 言語 (日本語 `/`、英語 `/en/`、簡体字 `/zh/`、繁體中文 `/tw/`、韓国語 `/ko/` ほか) の紹介ページと、過去の版を載せるアーカイブ (`/archive/`、`/<言語>/archive/`)。Cloudflare Pages にそのまま置けます。パッケージ管理と実行は bun です。

```sh
bun install
bun run dev        # http://localhost:4321
bun run build      # dist/ に静的ファイルを出力
bun run preview
```

## Cloudflare Pages に公開する

Pages のプロジェクトを作り、リポジトリをつなぐときの設定:

| 項目 | 値 |
| --- | --- |
| ルートディレクトリ | `web` |
| ビルドコマンド | `bun run build` |
| ビルド出力 | `dist` |

直接アップロードするなら、`bun run build` のあとに `bunx wrangler pages deploy dist --project-name kawaiiplayer2` です。
`public/_headers` で、ハッシュ付きのファイルを 1 年キャッシュしています。

## 公開前にやること

- 新しい版を出したら、`src/config.ts` の `RELEASES` の先頭に足し (トップの「ダウンロード」は先頭の版)、各言語の変更点を `src/i18n.ts` の `archive.notes` に同じ版の名前で書く。Pages の 1 ファイルは 25MB までなので、インストーラーは Cloudflare の配布先 (distribution.mashiro3.com) に置く。
- 公開するドメインが決まったら、`astro.config.mjs` に `site` を足す (canonical が出ます)。

## 画面写真の撮り直し

ページの画面写真は、アプリ (デバッグビルド) の実画面です。曲名・アーティスト・ジャケットはすべて架空のデモデータで、実際のライブラリは使いません。

```sh
cd dev && cargo build                                   # 先にアプリをビルド
powershell.exe -File web/scripts/make-demo-library.ps1 -Out <デモ置き場>   # 架空のデモ音楽を作る (Windows PowerShell 5.1)
pwsh web/scripts/capture-app.ps1 -Demo <デモ置き場> -Out <生の画像の置き場>
bun run shots <生の画像の置き場>                          # 縁を切って src/assets/shots/ へ
```

共有カード (`public/og.png`) は、ビルドして `preview` を立てたあと `bun scripts/shoot.mjs http://localhost:4321 --og` で撮り直せます (Edge か Chrome が必要。`CHROME_PATH` で指定)。

## デザイン

Hallmark の Ultraviolet (night) を土台にしています。色とフォントは `src/styles/tokens.css` のトークンだけを使い、英語の見出しとボタンは小文字です。
