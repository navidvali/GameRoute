import { test, expect, type Page } from "@playwright/test";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
const url = pathToFileURL(resolve("preview/index.html")).href;
const open = (page: Page) =>
  page.getByRole("button", { name: "Diagnostics" }).click();

function fixture(id: number, address: string, avg = 20) {
  const stats = {
    avg,
    p50: avg,
    p95: avg,
    p99: avg,
    score: 100,
    jitter: 0,
    loss: 0,
  };
  return {
    id,
    started: 1700000000 + id,
    interrupted: false,
    demo: false,
    count: 4,
    interval: 500,
    targets: [
      {
        name: "Region " + id,
        address,
        points: [0, 1, 2, 3].map(
          (i) => [i * 500, avg] as [number, number | null],
        ),
        sent: 4,
        stats,
        error: null,
      },
    ],
  };
}
async function inspect(page: Page, id: number) {
  await page.locator("nav").getByText("History").click();
  await page.getByText("Test #" + id, { exact: true }).click();
}

async function download(page: Page) {
  const downloaded = page.waitForEvent("download");
  await page.getByRole("button", { name: "Export report" }).click();
  return readFile(await (await downloaded).path(), "utf-8");
}

test("charts mark the selected server's spikes and route gaps stay unknown", async ({
  page,
}) => {
  await page.goto(url);
  await expect(page.locator(".spike-marker")).toHaveCount(1);
  await open(page);
  await expect(page.locator(".path-card")).toContainText("Simulated route");
  await expect(page.locator(".hop-node")).toHaveCount(8);
  await expect(page.locator(".hop.timeout")).toHaveCount(1);
  await expect(page.locator(".hop-change").nth(4)).toHaveText("—");
  await expect(page.locator(".spike-list")).toContainText("#55");
  await page.locator(".targets").getByText("London").click();
  await expect(
    page.getByRole("heading", { name: "Route to London" }),
  ).toBeVisible();
  await expect(page.locator(".suggest")).toHaveText("Frankfurt");
  await page.locator(".suggest").click();
  await expect(page.locator(".context strong")).toHaveText("Frankfurt");
  await page.getByText("Back to charts").click();
  await page.getByRole("button", { name: "Jitter", exact: true }).click();
  await expect(page.locator(".spike-marker")).toHaveCount(0);
});

test("text and JSON exports omit identifiers unless explicitly included", async ({
  page,
}) => {
  await page.goto(url);
  await open(page);
  const txt = await download(page);
  expect(txt).toContain("DEMO DATA");
  expect(txt).toContain("Hop 4   timeout");
  expect(txt).not.toMatch(/Frankfurt|London|127\.0\.0\.1|192\.0\.2\./);
  await page.getByLabel("Report format").selectOption("json");
  const raw = await download(page);
  expect(raw).not.toMatch(/Frankfurt|Amsterdam|London|address"|192\.0\.2\./);
  const data = JSON.parse(raw);
  expect(data.recommended).toBe("Server 1");
  expect(data.servers[0].observations).toHaveLength(120);
  expect(data.route.hops[3].samples).toEqual([null, null]);
  expect(data.route.hops[4].deltaMs).toBeNull();
  await page.getByLabel("Include names and IP addresses").check();
  const detailed = JSON.parse(await download(page));
  expect(detailed.route.hops[0].samples[0].address).toBe("192.0.2.1");
  expect(detailed.servers[0].name).toBe("Frankfurt");
});

test("saved comparisons match by IP and ignore newer, interrupted and demo tests", async ({
  page,
}) => {
  const ip = "192.0.2.20";
  const list = [
    fixture(7, ip),
    fixture(6, ip),
    { ...fixture(5, ip), interrupted: true },
    { ...fixture(4, ip), demo: true },
    fixture(3, "192.0.2.21"),
    fixture(2, ip, 35),
    fixture(1, ip, 10),
  ];
  await page.goto(url);
  await page.evaluate(
    (rows) => localStorage.setItem("gameroute:history", JSON.stringify(rows)),
    list,
  );
  await inspect(page, 6);
  await open(page);
  const select = page.getByLabel("Compare with saved test");
  await expect(select.locator("option")).toHaveCount(2);
  await expect(select).toHaveValue("2");
  await expect(page.locator(".changes")).toContainText("-15 ms");
  await select.selectOption("1");
  await expect(page.locator(".changes")).toContainText("+10 ms");
  await expect(page.getByText("Trace now")).toBeDisabled();
  await expect(page.locator(".suggest")).toHaveCount(0);
  expect(await download(page)).toContain("change 10 ms");
});

test("spikes require three recent replies and recommendations reject ties", async ({
  page,
}) => {
  const r = fixture(1, "192.0.2.22");
  const values = [10, 10, null, 10, 25, ...Array(20).fill(null), 80];
  r.count = r.targets[0].sent = values.length;
  r.targets[0].points = values.map((v, i) => [i * 500, v]);
  r.targets[0].stats.loss = 81;
  const tied = fixture(2, "192.0.2.19");
  tied.targets.push(fixture(3, "192.0.2.44").targets[0]);
  await page.goto(url);
  await page.evaluate(
    (rows) => localStorage.setItem("gameroute:history", JSON.stringify(rows)),
    [tied, r],
  );
  await inspect(page, 1);
  await open(page);
  await expect(page.locator(".spike-list>div")).toHaveCount(1);
  await expect(page.locator(".spike-list")).toContainText("#5");
  await inspect(page, 2);
  await open(page);
  await expect(page.locator(".pick")).toContainText("No clear pick");
});

test("native bridge streams, cancels, retries, and honors the final route", async ({
  page,
}) => {
  await page.addInitScript(
    (row) => {
      let cancel: () => void;
      let attempt = 0;
      Object.assign(window, {
        isTauri: true,
        __TAURI_INTERNALS__: {
          transformCallback: () => 1,
          invoke: async (cmd: string, args: any) => {
            if (cmd === "history") return [row];
            if (cmd === "trace_route") {
              if (args.address !== row.targets[0].address)
                throw Error("Wrong address");
              const hop = { ttl: 1, status: "timeout", samples: [null, null] };
              args.progress.onmessage(hop);
              if (++attempt === 1)
                return new Promise((_, reject) => {
                  cancel = () => reject(Error("Stopped"));
                });
              if (attempt === 2) throw Error("Network unavailable");
              return [
                hop,
                {
                  ttl: 2,
                  status: "reached",
                  samples: [
                    { status: "reached", address: args.address, ms: 3 },
                    null,
                  ],
                },
              ];
            }
            if (cmd === "stop_trace") {
              cancel();
              return;
            }
            throw Error("Unexpected command " + cmd);
          },
        },
      });
    },
    fixture(1, "192.0.2.17"),
  );
  await page.goto(url);
  await inspect(page, 1);
  await open(page);
  await expect(page.locator(".hop-node")).toHaveCount(0);
  await page.getByText("Trace now").click();
  await expect(page.locator(".hop-node")).toHaveCount(1);
  await expect(
    page.getByRole("button", { name: "Export report" }),
  ).toBeDisabled();
  await page.getByText("Stop trace").click();
  await expect(page.locator(".path-summary")).toContainText("Stopped");
  await page.getByText("Trace again").click();
  await expect(page.getByRole("alert")).toContainText("Network unavailable");
  await page.getByText("Trace again").click();
  await expect(page.locator(".path-summary")).toContainText(
    "Destination reached",
  );
  await expect(page.locator(".hop-node")).toHaveCount(2);
});

test("diagnostics fit mobile and desktop in both themes", async ({ page }) => {
  await page.goto(url);
  await open(page);
  for (const width of [390, 900, 1280]) {
    await page.setViewportSize({ width, height: 850 });
    await page.getByLabel("Switch theme").click();
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(width);
    await expect(
      page.getByRole("button", { name: "Export report" }),
    ).toBeVisible();
  }
});
