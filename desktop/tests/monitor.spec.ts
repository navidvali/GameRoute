import { expect, test } from "@playwright/test";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const url = pathToFileURL(resolve("preview/index.html")).href;

test("focus a different server, inspect jitter and toggle a line", async ({
  page,
}) => {
  await page.goto(url);
  await expect(
    page.getByRole("heading", { name: "Connection monitor" }),
  ).toBeVisible();
  await page.getByRole("row").filter({ hasText: "London" }).click();
  await expect(page.locator(".context strong")).toHaveText("London");
  await page.getByRole("button", { name: "Jitter", exact: true }).click();
  await page.getByLabel("Chart time range").selectOption("15000");
  await expect(page.getByRole("img", { name: /Jitter over/ })).toBeVisible();
  await page.locator(".legend button").first().click();
  await expect(page.locator(".lines g")).toHaveCount(2);
  await page.locator(".plot").hover();
  await expect(page.locator(".tip")).toBeVisible();
  await page.getByLabel("Switch theme").click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
});

test("save a short demo, load the chart after restart and stop another run", async ({
  page,
}) => {
  await page.goto(url);
  await page.getByLabel("Test settings").click();
  await page.getByLabel("Probes per server").fill("4");
  await page.getByLabel("Interval (ms)").fill("250");
  await page.getByText("Save settings").click();
  await page.getByText("Start test").click();
  await expect(page.getByText("Saved test #1")).toBeVisible();
  await page.reload();
  await page.locator("nav").getByText("History").click();
  await page.getByText(/Test #1/).click();
  await expect(page.getByText("4 probes")).toBeVisible();
  await expect(page.locator(".lines g")).toHaveCount(3);
  await page.locator("nav").getByText("Monitor").click();
  await page.getByText("Start test").click();
  await page.getByText("Stop test").click();
  await expect(page.getByText("Saved test #2")).toBeVisible();
  await expect(page.getByText(/Stopped early/)).toBeVisible();
});

test("game profile validation, persistence, editing and deletion", async ({
  page,
}) => {
  await page.goto(url);
  const profiles = page.locator("nav").getByText("Game profiles");
  await profiles.click();
  await page.getByText("New profile").click();
  await page.getByLabel("Profile name").fill("My servers");
  await page.getByLabel("Server name").fill("Local");
  await page.getByLabel("Hostname or IPv4").fill("127.0.0.1");
  await page.getByText("Add server").click();
  await page.getByLabel("Server name").last().fill("Second");
  await page.getByLabel("Hostname or IPv4").last().fill("127.0.0.1");
  await page.getByText("Save profile").click();
  await expect(
    page.getByText("Use a different address for each server."),
  ).toBeVisible();
  await page.getByLabel("Hostname or IPv4").last().fill("127.0.0.2");
  await page.getByText("Save profile").click();
  await expect(page.getByText("Start test")).toBeDisabled();
  await page.reload();
  await profiles.click();
  await page.getByLabel("Edit My servers").click();
  await page.getByLabel("Profile name").fill("Home");
  await page.getByText("Save profile").click();
  await profiles.click();
  await page.getByLabel("Delete Home").click();
  await page
    .getByRole("button", { name: "Delete profile", exact: true })
    .click();
  await expect(page.getByLabel("Delete Home")).toHaveCount(0);
});

test("private sessions stay out of history", async ({ page }) => {
  await page.goto(url);
  await page.getByLabel("Test settings").click();
  await page.getByLabel("Save test history on this device").uncheck();
  await page.getByText("Save settings").click();
  await page.getByText("Start test").click();
  await page.getByText("Stop test").click();
  await page.locator("nav").getByText("History").click();
  await expect(page.getByText("No saved tests yet")).toBeVisible();
});

test("identify the server with a malformed IPv4 address before saving", async ({
  page,
}) => {
  await page.goto(url);
  await page.locator("nav").getByText("Game profiles").click();
  await page.getByText("New profile").click();
  await page.getByLabel("Profile name").fill("Home network");
  await page.getByLabel("Server name").fill("Router");
  await page.getByLabel("Hostname or IPv4").fill("999.12.0.1");
  await page.getByText("Save profile").click();
  await expect(page.getByRole("alert")).toContainText(
    "Router — Use four decimal IPv4 octets",
  );
  await page.getByLabel("Hostname or IPv4").fill("224.0.0.1");
  await page.getByText("Save profile").click();
  await expect(page.getByRole("alert")).toContainText("unicast");
});

test("invalid stored settings fall back safely and history can be retried", async ({
  page,
}) => {
  await page.goto(url);
  await page.evaluate(() => {
    localStorage.setItem(
      "gameroute:options",
      JSON.stringify({ count: 99999, save: false }),
    );
    localStorage.setItem("gameroute:profiles", "[null]");
    localStorage.setItem("gameroute:history", '{"wrong":true}');
  });
  await page.reload();
  await page.getByLabel("Test settings").click();
  await expect(page.getByLabel("Probes per server")).toHaveValue("60");
  await expect(
    page.getByLabel("Save test history on this device"),
  ).not.toBeChecked();
  await page.getByLabel("Close dialog").click();
  await page.locator("nav").getByText("History").click();
  await expect(page.getByText("History unavailable")).toBeVisible();
  await page.evaluate(() => localStorage.removeItem("gameroute:history"));
  await page.getByText("Retry history").click();
  await expect(page.getByText("No saved tests yet")).toBeVisible();
});

test("a failed native command returns the monitor to a retryable state", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async () => {
          throw Error("Server lookup failed.");
        },
      },
    });
  });
  await page.goto(url);
  await page.getByText("Start test").click();
  await expect(page.getByRole("alert")).toContainText("Server lookup failed");
  await expect(page.getByText("Start test")).toBeEnabled();
  await expect(page.getByText("Demo data", { exact:true })).toBeVisible();
});
