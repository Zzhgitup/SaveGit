// Run only on an isolated GitHub-hosted Windows runner, never against a live library.
import { chromium, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdtemp, mkdir, readFile, writeFile, access } from "node:fs/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { setTimeout as delay } from "node:timers/promises";

if (
  process.env.GITHUB_ACTIONS !== "true" ||
  process.platform !== "win32" ||
  process.env.RUNNER_ENVIRONMENT !== "github-hosted"
)
  throw new Error("Isolated Windows CI only");

const root = await mkdtemp(join(tmpdir(), "SaveGit-"));
const folder = join(root, "test-game");
const save = join(folder, "slot.sav");
const exe = resolve("../out/SaveGit.exe");
await access(exe);
await mkdir(folder);
await writeFile(save, "first checkpoint");
const app = spawn(exe, [], {
  cwd: root,
  env: {
    ...process.env,
    LOCALAPPDATA: root,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
      "--remote-debugging-port=9237 --remote-debugging-address=127.0.0.1",
  },
});
let browser;
try {
  for (let i = 0; i < 60 && !browser; i++) {
    await delay(500);
    if (app.exitCode !== null)
      throw new Error("SaveGit exited with code " + app.exitCode);
    try {
      browser = await chromium.connectOverCDP("http://127.0.0.1:9237", {
        timeout: 2000,
      });
    } catch {}
  }
  if (!browser) throw new Error("WebView2 did not start");
  const context = browser.contexts()[0];
  const page =
    context.pages()[0] ||
    (await context.waitForEvent("page", { timeout: 10000 }));
  page.setDefaultTimeout(10000);
  await expect(page.getByRole("heading", { name: "游戏库" })).toBeVisible({
    timeout: 12000,
  });
  await expect(page.locator(".problem")).toHaveCount(0);
  // Abort if data isolation isn't active before interacting with any files.
  const path = await page.evaluate(
    async () => (await window.go.main.App.State()).Root,
  );
  expect(path).toBe(join(root, "SaveGit", "Library"));
  await page.getByText("添加游戏", { exact: true }).click();
  const modal = page.getByRole("dialog");
  await modal.getByPlaceholder("输入游戏名称").fill("测试游戏");
  await modal.getByPlaceholder("只选择这款游戏的存档子目录").fill(folder);
  await modal.getByRole("button", { name: "添加游戏" }).click();
  await page.locator(".openGame").click();
  await writeFile(save, "new checkpoint");
  await page.locator(".hist").click();
  await expect(modal.getByText("slot.sav")).toBeVisible();
  await modal.getByText("恢复此快照").click();
  await modal.getByRole("checkbox").check();
  await modal.getByText("确认恢复", { exact: true }).click();
  await expect(modal).not.toBeVisible();
  expect(await readFile(save, "utf8")).toBe("first checkpoint");
  await expect(page.locator(".hist")).toHaveCount(2);
  console.log(
    "WebView2 started; native backup, safety snapshot and restore succeeded",
  );
} finally {
  if (browser) await browser.close().catch(() => {});
  app.kill();
}
