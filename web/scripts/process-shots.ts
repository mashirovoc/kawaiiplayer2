// capture-app.ps1 が撮った生のスクリーンショットから、ウィンドウ枠の外の黒い縁を切り落とし、
// 角を丸めて src/assets/shots/ に置く。   bun scripts/process-shots.ts <入力フォルダ>
import sharp from "sharp";
import { readdirSync, mkdirSync } from "node:fs";
import { join } from "node:path";

const input = process.argv[2];
if (!input) throw new Error("入力フォルダを指定してください");
const out = join(import.meta.dir, "../src/assets/shots");
mkdirSync(out, { recursive: true });

// PrintWindow の出力は、右・左・下に 8px の透明な枠が黒く写る
const W = 1280;
const H = 831;
const R = 12;
const mask = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}"><rect width="${W}" height="${H}" rx="${R}" ry="${R}" fill="#fff"/></svg>`);

for (const f of readdirSync(input).filter((n) => n.endsWith(".png") && !n.startsWith("mini"))) {
  await sharp(join(input, f))
    .extract({ left: 8, top: 0, width: W, height: H })
    .composite([{ input: mask, blend: "dest-in" }])
    .png({ compressionLevel: 9 })
    .toFile(join(out, f));
  console.log("processed", f);
}
