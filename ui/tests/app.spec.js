import { test, expect } from "@playwright/test";

// The production bundle talks to the same window.go interface in WebView2.
// Keep fixture state out of the shipped app and never access real directories.
async function open(page, populated = false) {
  await page.addInitScript((populated) => {
    const games = ["暮色边境", "青岚物语", "星际旅人"].map((Name, Cover) => ({
      Name,
      Cover,
      ID: String(Cover + 1),
      Dir: "D:/Game/Saves/" + Cover,
      Star: Cover === 0,
      Exe: "",
      Auto: false,
    }));
    const notes = [
      "北境哨站 · 出发前",
      "退出游戏时自动备份",
      "抵达空间站",
      "恢复前自动备份",
      "首次备份",
    ];
    const state = {
      Games: populated ? games : [],
      History: populated
        ? notes.map((Note, i) => ({
            ID: String(i),
            GameID: games[i % 3].ID,
            Name: games[i % 3].Name,
            CreatedAt: new Date(2026, 5, 16 - i, 19, 30 - i).toISOString(),
            Size: 18481700 - i * 3150497,
            Count: 3,
            Note,
          }))
        : [],
      Used: populated ? 53298000 : 0,
      Repo: populated ? "player/saves" : "",
      Uploaded: populated ? ["0", "1", "2", "3", "4"] : [],
    };
    window.go = {
      main: {
        App: {
          State: () => JSON.parse(JSON.stringify(state)),
          PickFolder: () => "D:/Game/Save",
          Inspect: () => ({ Size: 123456, Count: 3 }),
          SaveGame: (g) => {
            g.ID = g.ID || "1";
            state.Games = [g];
            return g.ID;
          },
          Backup: (GameID, Note) =>
            state.History.unshift({
              GameID,
              Note,
              ID: "a",
              CreatedAt: new Date().toISOString(),
              Count: 1,
              Size: 8,
            }),
          Files: () => [{ path: "slot1.sav", size: 8 }],
          Verify: () => true,
          Restore: () => true,
          Sync: (repo) => {
            state.Repo = repo;
            state.Uploaded = state.History.map((s) => s.ID);
          },
        },
      },
    };
  }, populated);
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "游戏库" })).toBeVisible();
}
async function capture(page, name) {
  if (process.env.SAVEGIT_SHOTS)
    await page.screenshot({ path: "../docs/" + name + ".png" });
}
test("first backup, verify and explicit restore confirmation", async ({
  page,
}) => {
  await open(page);
  const button = (name) => page.getByRole("button", { name, exact: true });
  await capture(page, "welcome");
  await button("添加游戏").click();
  const modal = page.getByRole("dialog");
  await modal.getByPlaceholder("输入游戏名称").fill("游戏甲");
  await modal.getByText("浏览").first().click();
  await expect(modal.getByText(/3 个文件/)).toBeVisible();
  await page.setViewportSize({ width: 900, height: 610 });
  await capture(page, "add");
  await modal.getByText("添加游戏").last().click();
  await page.locator("article .openGame").click();
  await page.locator(".hist").click();
  await expect(modal.getByText("slot1.sav")).toBeVisible();
  await button("校验快照").click();
  await expect(page.getByText("完整性校验通过")).toBeVisible();
  await button("恢复此快照").click();
  await expect(button("确认恢复")).toBeDisabled();
  await modal.getByRole("checkbox").check();
  await button("确认恢复").click();
  await expect(modal).not.toBeVisible();
  await expect(page.getByText(/已恢复存档/)).toBeVisible();
});
test("library, history, search, cloud disclosure", async ({ page }) => {
  await open(page, true);
  await expect(page.locator("article")).toHaveCount(3);
  await capture(page, "library");
  await page.getByPlaceholder("搜索游戏").fill("星际");
  await expect(page.locator("article")).toHaveCount(1);
  await page.getByText("快照历史", { exact: true }).first().click();
  await expect(page.locator(".hist")).toHaveCount(5);
  await page.getByText("云端同步", { exact: true }).first().click();
  await page.getByText("保存并同步").click();
  await expect(page.getByText(/明文保存/)).toBeVisible();
  await page.getByText("开始同步").click();
  await expect(page.getByText("云端同步完成")).toBeVisible();
});
