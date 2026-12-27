import { expect, test } from "@playwright/test";
import { open } from "./fixture.js";

const button = (scope, name) =>
  scope.getByRole("button", { name, exact: true });
const requests = (page, action) =>
  page.evaluate(
    (action) => window.requests.filter((r) => r.action === action),
    action,
  );

test("first run, directory inspection, cover and immediate backup", async ({
  page,
}) => {
  await open(page);
  await page.keyboard.press("Control+n");
  const dialog = page.getByRole("dialog");
  const add = button(dialog, "添加游戏");
  await expect(page.getByLabel("游戏名称")).toBeFocused();
  await expect(add).toBeDisabled();
  await page.getByLabel("游戏名称").fill("暮色边境");
  await button(dialog, "浏览").first().click();
  await expect(dialog).toContainText("3 个文件");
  await button(dialog, "星环之境").click();
  await button(dialog, "浏览").last().click();
  await expect(
    dialog.getByRole("switch", { name: /退出游戏后/ }),
  ).toBeChecked();
  await add.click();
  await expect(dialog).not.toBeVisible();
  await expect(page.locator(".openGame .art-5")).toHaveCount(1);
  await expect(page.locator(".hist")).toContainText("首次备份");
  expect(await requests(page, "save_game")).toMatchObject([
    {
      first_backup: true,
      game: {
        Name: "暮色边境",
        Cover: 5,
        Auto: true,
        Exe: "D:\\Games\\Frontier\\Game.exe",
        Dir: "D:\\Games\\Frontier\\SaveGames",
      },
    },
  ]);
});

test("candidate directories require a choice and empty folders skip the first backup", async ({
  page,
}) => {
  await open(page, { empty: true });
  await button(page, "添加游戏").click();
  const dialog = page.getByRole("dialog");
  await page.getByLabel("游戏名称").fill("Frontier");
  await button(dialog, "按名称查找").click();
  await expect(page.getByLabel("存档文件夹")).toHaveValue("");
  await button(dialog, "D:\\Games\\Frontier\\Saves").click();
  await expect(dialog).toContainText("空目录");
  await button(dialog, "添加游戏").click();
  await expect(page.locator("article")).toContainText("尚未备份");
  expect((await requests(page, "save_game"))[0].first_backup).toBe(false);
  await button(page, "备份").click();
  await expect(page.locator("#note")).toBeFocused();
  await page.locator("#note").fill("完成序章");
  await page.keyboard.press("Enter");
  await expect(page.locator(".hist")).toContainText("完成序章");
});

test("search, sorting, favorites, history and layout survive navigation", async ({
  page,
}) => {
  await open(page, { populated: true });
  await button(page, "收藏青岚物语").click();
  await page.keyboard.press("Control+2");
  await expect(page.locator("article")).toHaveCount(2);
  await page.getByLabel("筛选游戏").selectOption("auto");
  await expect(page.locator(".openGame")).toContainText("青岚物语");
  await page.keyboard.press("Control+f");
  await expect(page.locator("#search")).toBeFocused();
  await page.locator("#search").fill("不存在");
  await expect(page.getByText("没有找到相关游戏")).toBeVisible();
  await button(page, "清除筛选").click();
  await page.getByLabel("游戏排序").selectOption("added");
  await button(page, "列表视图").click();
  await expect(page.locator(".openGame").first()).toContainText("青岚物语");
  await page.locator("#search").fill("青岚");
  await page.locator(".openGame").click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("青岚物语");
  await expect(page.locator(".hist")).toHaveCount(3);
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(page.locator("#search")).toHaveValue("青岚");
  await page.keyboard.press("Escape");
  await expect(page.locator(".openGame")).toHaveCount(2);
  await page.keyboard.press("Control+b");
  await page.reload();
  await expect(
    page.locator(".compact-sidebar .game-list .openGame"),
  ).toHaveCount(3);
  await expect(page.getByLabel("游戏排序")).toHaveValue("added");
});

test("bookmarks persist locally and history filters combine", async ({
  page,
}) => {
  await open(page, { populated: true });
  await page.locator(".mark").first().click();
  await page.reload();
  await button(page, "快照历史").click();
  await page.getByLabel("快照筛选").selectOption("pinned");
  await expect(page.locator(".hist")).toHaveCount(1);
  await page.getByLabel("按游戏筛选").selectOption("2");
  await expect(page.getByText("没有匹配的快照")).toBeVisible();
  await button(page, "重置").click();
  await page.getByLabel("快照筛选").selectOption("pending");
  await expect(page.locator(".hist")).toContainText("前往北境");
  await button(page, "重置").click();
  await page.getByLabel("搜索游戏或备注").fill("空港");
  await expect(page.locator(".hist")).toHaveCount(2);
});

test("large histories and manifests paginate and search beyond the first page", async ({
  page,
}) => {
  await open(page, { populated: true, many: true });
  await page.keyboard.press("Control+3");
  await expect(page.locator(".hist")).toHaveCount(40);
  await button(page, "显示更多快照").click();
  await expect(page.locator(".hist")).toHaveCount(80);
  await page.locator(".hist").first().click();
  await expect(page.locator(".files>div")).toHaveCount(40);
  await button(page, "显示更多文件").click();
  await expect(page.locator(".files>div")).toHaveCount(80);
  await page.keyboard.press("Control+f");
  await expect(page.locator("#file-query")).toBeFocused();
  await page.locator("#file-query").fill("SLOT249");
  await expect(page.locator(".files>div")).toHaveCount(1);
  await expect(page.locator(".files")).toContainText("slot249.sav");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(page.locator(".hist").first()).toBeFocused();
});

test("verification and restore require a preview and an explicit fresh confirmation", async ({
  page,
}) => {
  await open(page, { populated: true });
  const dialog = page.getByRole("dialog");
  await page.locator(".hist").first().click();
  await button(dialog, "校验快照").click();
  await expect(dialog.getByRole("status")).toContainText("完整性校验通过");
  await button(dialog, "恢复此快照").click();
  await expect(dialog).toContainText("D:\\Games\\Saves\\Frontier");
  await expect(button(dialog, "确认恢复")).toBeDisabled();
  await button(dialog, "新增 1").click();
  await expect(page.locator(".files")).toContainText("slot2.sav");
  await button(dialog, "保留 1").click();
  await expect(page.locator(".files")).toContainText("settings.ini");
  await dialog.getByRole("checkbox").check();
  await button(dialog, "返回").click();
  await button(dialog, "恢复此快照").click();
  await expect(button(dialog, "确认恢复")).toBeDisabled();
  expect(await requests(page, "restore")).toEqual([]);
  await dialog.getByRole("checkbox").check();
  await button(dialog, "确认恢复").click();
  await expect(dialog).toBeHidden();
  expect(await requests(page, "restore")).toEqual([
    {
      action: "restore",
      id: "0",
      dir: "D:\\Games\\Saves\\Frontier",
      revision: "confirmed-revision",
    },
  ]);
  await expect(page.locator(".hist").first()).toContainText("恢复前自动备份");
});

test("running games block manual backup and restore", async ({ page }) => {
  await open(page, { populated: true, running: true });
  await expect(button(page, "备份").first()).toBeDisabled();
  await page.locator(".hist").first().click();
  await expect(page.getByRole("dialog")).toContainText("游戏仍在运行");
  await expect(button(page, "恢复此快照")).toBeDisabled();
  expect(await requests(page, "preview_restore")).toEqual([]);
});

test("a failed restore retains context, clears consent and refreshes the library", async ({
  page,
}) => {
  await open(page, { populated: true, failure: "restore" });
  await page.locator(".hist").first().click();
  await button(page, "恢复此快照").click();
  await page.getByRole("checkbox").check();
  await button(page, "确认恢复").click();
  await expect(page.getByRole("alert")).toContainText("模拟失败");
  await expect(button(page, "确认恢复")).toBeDisabled();
  expect(await requests(page, "state")).toHaveLength(2);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("alert")).toBeHidden();
});

test("relink imported games without overwriting files and detach with consent", async ({
  page,
}) => {
  await open(page, { populated: true, unlinked: true });
  await page.locator(".hist").first().click();
  await button(page, "关联本机目录").click();
  const dialog = page.getByRole("dialog");
  await button(dialog, "浏览").first().click();
  await button(dialog, "关联目录").click();
  await expect(dialog).toBeHidden();
  expect(await requests(page, "restore")).toEqual([]);
  await page.locator(".openGame").first().click();
  await button(page, "游戏设置").click();
  await button(dialog, "取消关联").click();
  expect(await requests(page, "detach")).toEqual([]);
  await button(dialog, "取消关联").click();
  await expect(page.locator(".openGame").first()).toContainText("待关联目录");
  await expect(page.locator(".storage")).toContainText("9 个快照");
});

test("sync discloses the destination and scope, then clears credentials from the UI", async ({
  page,
}) => {
  await open(page, { populated: true, disconnected: true });
  await page.keyboard.press("Control+4");
  await page.locator("#repo").fill("player/saves");
  await page.locator("#token").fill("mock-value");
  await page.getByRole("switch").check();
  await button(page, "连接并同步").click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("全部 9 份快照");
  await expect(dialog).toContainText("player/saves");
  await expect(dialog).toContainText("明文");
  expect(await requests(page, "sync")).toEqual([]);
  await button(dialog, "开始同步").click();
  await expect(page.locator("#token")).toHaveValue("");
  await expect(page.locator(".summary")).toContainText("0 个待同步");
  expect(await requests(page, "sync")).toMatchObject([
    { repo: "player/saves", auto: true },
  ]);
  expect(await page.evaluate(() => JSON.stringify(localStorage))).not.toContain(
    "mock-value",
  );
  await page.locator("#repo").fill("player/other");
  await button(page, "保存并同步").click();
  await expect(dialog).toBeHidden();
  await expect(page.locator("#token")).toBeFocused();
  await button(page, "断开连接").click();
  await button(dialog, "断开连接").click();
  await expect(page.locator("#repo")).toHaveValue("");
  await expect(page.getByRole("switch")).not.toBeChecked();
});

test("help sheets, keyboard navigation and external links use explicit commands", async ({
  page,
}) => {
  await open(page);
  await page.getByRole("button", { name: /找到存档位置/ }).click();
  await expect(page.getByRole("dialog")).toContainText("%APPDATA%");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+,");
  await expect(page.locator("h1")).toHaveText("设置与帮助");
  await button(page, "如何自动备份？").click();
  await expect(page.getByRole("dialog")).toContainText("5 秒");
  await button(page, "知道了").click();
  await button(page, "查看源码").click();
  expect(await requests(page, "help")).toMatchObject([{ topic: "source" }]);
});
