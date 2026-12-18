// インストーラーの配布先 (Cloudflare 側に置いたファイル)。新しい版を出したら、RELEASES の先頭に足す (新しい順)。
// 各版の変更点は、i18n.ts の archive.notes に、同じ版の名前で書く。
const BASE = "https://distribution.mashiro3.com/kawaiiplayer2";

export interface Release {
  version: string;
  /** 配布ファイルのおよその大きさ */
  size: string;
  url: string;
}

export const RELEASES: Release[] = [
  { version: "0.2.1", size: "96 MB", url: `${BASE}/0.2.1/kawaiiplayer2-setup-0.2.1.exe` },
  { version: "0.2.0", size: "96 MB", url: `${BASE}/0.2.0/kawaiiplayer2-setup-0.2.0.exe` },
  { version: "0.1.0", size: "61 MB", url: `${BASE}/0.1.0/kawaiiplayer2-setup-0.1.0.exe` },
];

/** トップページの「ダウンロード」は、いつも最新の版 */
export const DOWNLOAD_URL = RELEASES[0].url;
export const VERSION = RELEASES[0].version;
