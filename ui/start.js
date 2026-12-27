// Keep native events outside the generated wasm-bindgen glue.
import init from "./savegit.js";
try {
  await window.__TAURI__?.event?.listen("savegit", ({ payload }) =>
    window.dispatchEvent(new CustomEvent("savegit", { detail: payload })),
  );
  await init();
} catch (error) {
  document.querySelector("#app").textContent =
    "打开游戏库失败，请重新启动 SaveGit。";
  console.error(error);
}
