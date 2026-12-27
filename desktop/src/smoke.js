async function runSmoke([dir, root]) {
  const invoke = window.__TAURI__.core.invoke;
  const call = async (action, args = {}) =>
    (await invoke("dispatch", { request: { action, ...args } })).data;
  async function waitFor(selector) {
    for (let i = 0; i < 200; i++) {
      if (document.querySelector(selector)) return;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw Error(
      "Missing " + selector + " in " + document.body.innerText.slice(0, 300),
    );
  }
  try {
    await waitFor(".welcome");
    if ((await call("state")).root !== root) throw Error("Incorrect library");
    const state = await call("save_game", {
      game: { Name: "测试游戏", Dir: dir },
      first_backup: true,
    });
    const id = state.history[0].id;
    window.dispatchEvent(new CustomEvent("savegit", { detail: "status" }));
    await waitFor(".openGame");
    if ((await call("files", { id }))[0].path !== "slot.sav")
      throw Error("Missing save");
    await call("verify", { id });
    await invoke("smoke_edit");
    const plan = await call("preview_restore", { id, dir });
    if (plan.replace[0] !== "slot.sav") throw Error("Incorrect preview");
    const result = await call("restore", { id, dir, revision: plan.revision });
    if (
      result.history.length !== 2 ||
      !result.history.some((s) => s.note === "恢复前自动备份" && s.size === 6)
    ) {
      throw Error("Missing safety snapshot");
    }
    await invoke("smoke_result", { error: "" });
  } catch (error) {
    await invoke("smoke_result", { error: String(error) });
  }
}
