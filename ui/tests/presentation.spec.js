import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { open } from "./fixture.js";

async function checkAccess(page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
    .analyze();
  const findings = violations.map((v) => ({
    rule: v.id,
    examples: v.nodes.slice(0, 3).map((n) => [n.target, n.failureSummary]),
  }));
  expect(findings).toEqual([]);
}

async function checkLayout(page) {
  const issues = await page.evaluate(() => {
    const problems = [];
    for (const el of document.querySelectorAll(
      "main, aside, .toolbar, article, .hist, dialog[open], .sheet, .actions, .toggle, .storage, .settings-form",
    )) {
      if (el.scrollWidth > el.clientWidth + 1)
        problems.push(el.className || el.tagName);
    }
    const brand = document.querySelector(".brand strong");
    if (
      brand &&
      brand.clientHeight > parseFloat(getComputedStyle(brand).lineHeight) + 1
    )
      problems.push("wrapped brand");
    for (const row of document.querySelectorAll(".snapshot")) {
      const rect = (sel) => row.querySelector(sel).getBoundingClientRect();
      if (rect(".status").right > rect(".mark").left + 1)
        problems.push("status overlaps bookmark");
      if (rect(".size").right > rect(".status").left + 1)
        problems.push("file size overlaps status");
    }
    return [...new Set(problems)];
  });
  expect(issues).toEqual([]);
}

for (const colorScheme of ["light", "dark"]) {
  test(
    colorScheme +
      " library, navigation and restore meet automated accessibility checks",
    async ({ page }) => {
      await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
      await open(page, { populated: true });
      await checkAccess(page);
      await page.locator(".hist").first().click();
      await page.getByRole("button", { name: "恢复此快照" }).click();
      await expect(
        page.getByRole("heading", { name: "恢复预览" }),
      ).toBeVisible();
      await checkAccess(page);
      await page.keyboard.press("Escape");
      await page.keyboard.press("Control+4");
      await checkAccess(page);
    },
  );
}

test("first-use and add dialogs meet automated accessibility checks", async ({
  page,
}) => {
  await open(page);
  await checkAccess(page);
  await page.keyboard.press("Control+n");
  await page.getByLabel("游戏名称").fill("暮色边境");
  await page.getByRole("button", { name: "浏览" }).first().click();
  await checkAccess(page);
});

for (const [width, height] of [
  [900, 610],
  [1180, 790],
  [1600, 900],
  [590, 395],
]) {
  test("no overlaps at " + width + " × " + height, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.emulateMedia({ reducedMotion: "reduce" });
    await open(page, { populated: true, many: true });
    await checkLayout(page);
    await page.getByRole("button", { name: "列表视图" }).click();
    await checkLayout(page);
    await page.keyboard.press("Control+n");
    await expect(page.getByRole("dialog")).toBeVisible();
    await checkLayout(page);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+3");
    await checkLayout(page);
    await page.locator(".hist").first().click();
    await page.getByRole("button", { name: "恢复此快照" }).click();
    await checkLayout(page);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+4");
    await checkLayout(page);
  });
}

test.describe("README examples", () => {
  test.skip(
    !process.env.SAVEGIT_SHOTS,
    "Set SAVEGIT_SHOTS to update documentation.",
  );
  test.beforeEach(async ({ page }) => {
    await page.clock.setFixedTime(new Date("2026-06-16T14:00:00Z"));
    await page.emulateMedia({ reducedMotion: "reduce" });
  });
  async function shot(page, name) {
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({
      path: "../docs/" + name + ".png",
      animations: "disabled",
      caret: "hide",
    });
  }
  test("welcome and directory inspection", async ({ page }) => {
    await open(page);
    await shot(page, "welcome");
    await page.keyboard.press("Control+n");
    await page.locator("#game-name").fill("暮色边境");
    await page.getByRole("button", { name: "浏览" }).first().click();
    await expect(page.locator(".scan")).toContainText("3 个文件");
    await shot(page, "add");
  });
  test("library, dark appearance, restore and detail", async ({ page }) => {
    await open(page, { populated: true });
    await shot(page, "library");
    await page.emulateMedia({ colorScheme: "dark" });
    await shot(page, "dark");
    await page.locator(".hist").first().click();
    await page.getByRole("button", { name: "恢复此快照" }).click();
    await expect(page.getByRole("heading", { name: "恢复预览" })).toBeVisible();
    await shot(page, "restore");
    await page.keyboard.press("Escape");
    await page.emulateMedia({ colorScheme: "light" });
    await page.locator(".openGame").first().click();
    await expect(page.locator(".banner")).toBeVisible();
    await shot(page, "game");
  });
});
