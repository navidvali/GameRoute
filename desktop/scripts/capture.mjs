// Capture the same self-contained UI that ships in the release. No external targets.
import { chromium } from "@playwright/test";
import { mkdir, readFile, mkdtemp, rm } from "node:fs/promises";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { resolve, join } from "node:path";
import { pathToFileURL } from "node:url";

const docs = resolve("../docs");
const launch = join(docs, "launch");
await mkdir(launch, { recursive: true });
const chrome = process.env.CHROMIUM_PATH;
const browser = await chromium.launch(
  chrome
    ? {
        executablePath: chrome,
        args: ["--no-zygote", "--use-gl=angle", "--use-angle=swiftshader"],
      }
    : {},
);
const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
await page.goto(pathToFileURL(resolve("preview/index.html")).href);
await page.locator(".lines").waitFor();
await page.evaluate(() => document.fonts.ready);
await page.screenshot({ path: join(docs, "monitor.png") });
await page.getByLabel("Switch theme").click();
await page.waitForTimeout(250);
await page.screenshot({ path: join(docs, "light.png") });
await page.getByLabel("Switch theme").click();
await page.mouse.move(0, 0);
await page.waitForTimeout(250);

await page.getByRole("button", { name: "Diagnostics" }).click();
await page.mouse.move(0, 0);
await page.screenshot({ path: join(docs, "diagnostics.png"), fullPage: true });
await page.getByRole("button", { name: "Back to charts" }).click();
if (process.argv.includes("--gif")) {
  const dir = await mkdtemp(join(tmpdir(), "gameroute-frames-"));
  let n = 0;
  const frame = async (repeats) => {
    const data = await page.screenshot();
    const { writeFile } = await import("node:fs/promises");
    for (let i = 0; i < repeats; i++)
      await writeFile(join(dir, String(n++).padStart(3, "0") + ".png"), data);
  };
  const sweep = async () => {
    const box = await page.locator(".plot").boundingBox();
    for (let i = 0; i <= 12; i++) {
      await page.mouse.move(
        box.x + box.width * (0.12 + 0.065 * i),
        box.y + box.height * 0.5,
      );
      await page.waitForTimeout(40);
      await frame(i === 5 ? 5 : 1);
    }
  };
  await frame(9);
  await sweep();
  await page.getByRole("row").filter({ hasText: "London" }).click();
  await page.mouse.move(0, 0);
  await frame(9);
  await page.getByRole("button", { name: "Diagnostics" }).click();
  await page.mouse.move(0, 0);
  await frame(15);
  await page.getByRole("button", { name: "Back to charts" }).click();
  await page.getByRole("button", { name: "Jitter", exact: true }).click();
  await frame(5);
  await sweep();
  await page.getByRole("button", { name: "Latency", exact: true }).click();
  await page.getByLabel("Switch theme").click();
  await page.mouse.move(0, 0);
  await page.waitForTimeout(250);
  await frame(10);
  await page.getByLabel("Switch theme").click();
  await page.getByRole("row").filter({ hasText: "Frankfurt" }).click();
  await page.mouse.move(0, 0);
  await page.waitForTimeout(250);
  await frame(5);
  execFileSync("ffmpeg", [
    "-loglevel",
    "error",
    "-y",
    "-framerate",
    "6",
    "-i",
    join(dir, "%03d.png"),
    "-filter_complex",
    "scale=896:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle",
    "-loop",
    "0",
    join(launch, "demo.gif"),
  ]);
  await rm(dir, { recursive: true });
}

const screenshot =
  "data:image/png;base64," +
  (await readFile(join(docs, "monitor.png"))).toString("base64");
const font =
  "data:font/woff2;base64," +
  (
    await readFile(
      "node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2",
    )
  ).toString("base64");
const mark = await readFile("src-tauri/icons/mark.svg", "utf8");
await page.setViewportSize({ width: 1280, height: 640 });
await page.setContent(`<style>
@font-face{font-family:Inter;src:url(${font}) format('woff2');font-weight:100 900}
*{box-sizing:border-box}body{margin:0;background:radial-gradient(ellipse at 92% 15%,#39301d 0%,transparent 49%),#101114;color:#f7f7f9;font-family:Inter;overflow:hidden}
.brand{position:absolute;left:62px;top:72px;display:flex;align-items:center;gap:10px;font-size:37px;font-weight:750;letter-spacing:-2px}
svg{width:61px;height:61px}main{position:absolute;left:68px;top:190px;font-weight:720;letter-spacing:-3.3px;font-size:60px;line-height:1.08}
strong{font-weight:720;color:#ffb739}p{font-size:20px;color:#c4c6ce;line-height:1.6;font-weight:440;letter-spacing:-.5px;margin-top:26px}
img{position:absolute;top:89px;left:560px;width:660px;border:1.5px solid #46464b;box-shadow:0 32px 80px #0008;border-radius:16px}
aside{position:absolute;left:69px;bottom:67px;color:#a4a6b0;font-size:16px;font-weight:560;letter-spacing:.3px}
</style><div class="brand">${mark} GameRoute</div>
<main>Find the spikes<br>your average<br><strong>ping hides.</strong><p>Compare latency, jitter and loss<br>across up to eight servers.</p></main><aside>Windows &nbsp; / &nbsp; Linux &nbsp; · &nbsp; Desktop + CLI</aside>
<img src="${screenshot}">`);
await page.evaluate(async () => {
  await document.fonts.ready;
  await document.querySelector("img").decode();
});
await page.screenshot({ path: join(launch, "social-preview.png") });
await browser.close();
