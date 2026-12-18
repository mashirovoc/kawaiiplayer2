// 出来上がったページを実際のブラウザで開いて撮る (確認用と、共有カード用の og.png)。
//   bun run build && bun run preview --port 4321 & ; bun scripts/shoot.mjs http://localhost:4321 [--og]
import puppeteer from "puppeteer-core";
import { mkdirSync } from "node:fs";
import { join } from "node:path";

const base = process.argv[2] ?? "http://localhost:4321";
const chrome = process.env.CHROME_PATH ?? "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
const out = join(import.meta.dir, "../.hallmark/shots");
mkdirSync(out, { recursive: true });

const browser = await puppeteer.launch({ executablePath: chrome, headless: true });
const page = await browser.newPage();

async function settle() {
  await page.evaluate(() => document.fonts.ready);
  await new Promise((r) => setTimeout(r, 900));
}

if (process.argv.includes("--og")) {
  await page.setViewport({ width: 1200, height: 630, deviceScaleFactor: 1 });
  await page.goto(base + "/", { waitUntil: "networkidle0" });
  await settle();
  await page.screenshot({ path: join(import.meta.dir, "../public/og.png") });
  console.log("og.png");
} else {
  await page.setViewport({ width: 1440, height: 900, deviceScaleFactor: 1 });
  for (const [name, path] of [["ja", "/"], ["en", "/en/"], ["ko", "/ko/"], ["de", "/de/"]]) {
    await page.goto(base + path, { waitUntil: "networkidle0" });
    await settle();
    const total = await page.evaluate(() => document.documentElement.scrollHeight);
    let i = 0;
    for (let y = 0; y < total; y += 800) {
      await page.evaluate((yy) => window.scrollTo(0, yy), y);
      await new Promise((r) => setTimeout(r, 650));
      await page.screenshot({ path: join(out, `${name}-${String(i).padStart(2, "0")}.png`) });
      i++;
    }
  }
}
await browser.close();
