// scripts/og-card.html (キャラクターのかわいい共有カード) を 1200x630 で撮って public/og.png にする。
//   bun scripts/og.mjs     (Edge か Chrome が必要。CHROME_PATH で指定)
import puppeteer from "puppeteer-core";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const chrome = process.env.CHROME_PATH ?? "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
const browser = await puppeteer.launch({ executablePath: chrome, headless: true, args: ["--allow-file-access-from-files"] });
const page = await browser.newPage();
await page.setViewport({ width: 1200, height: 630, deviceScaleFactor: 1 });
await page.goto(pathToFileURL(join(import.meta.dir, "og-card.html")).href, { waitUntil: "networkidle0" });
await page.evaluate(() => document.fonts.ready);
await new Promise((r) => setTimeout(r, 500));
await page.screenshot({ path: join(import.meta.dir, "../public/og.png") });
await browser.close();
console.log("public/og.png");
