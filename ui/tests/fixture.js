// Only used by Playwright. The production webview contains no fixture data,
// user tokens, network client or arbitrary path read/write commands.
export async function open(page, options = {}) {
  await page.addInitScript(
    ({ populated, many, running, disconnected, unlinked, empty, failure }) => {
      const games = [
        "暮色边境",
        "青岚物语",
        "霓虹旅人",
        "流沙之环",
        "雪岭王国",
        "星海回响",
      ].map((Name, Cover) => ({
        Name,
        Cover,
        ID: String(Cover + 1),
        Dir:
          "D:\\Games\\Saves\\" +
          ["Frontier", "Arashi", "Neon", "Dune", "Snow", "Galaxy"][Cover],
        Star: Cover === 0,
        Exe:
          Cover === 1 || (running && Cover === 0)
            ? "D:\\Game" + Cover + ".exe"
            : "",
        Auto: Cover === 1,
      }));
      const notes = [
        "前往北境哨站之前",
        "退出游戏时自动备份",
        "第三章 · 抵达空港",
        "恢复前自动备份",
        "首次备份",
        "穿过星环",
      ];
      const db = {
        games: populated ? games.slice(0, many ? 6 : 3) : [],
        history: [],
        root: "C:\\Users\\Player\\AppData\\Local\\SaveGit\\Library",
        repo: populated && !disconnected ? "player/saves" : "",
        last_sync:
          populated && !disconnected
            ? new Date(2026, 5, 16, 21, 45).toISOString()
            : "",
        auto_sync: false,
        running: running ? [games[0].Exe] : [],
        warning: "",
        used: populated ? 105217203 : 0,
      };
      const reply = (type, data) => ({ type, data });
      if (populated) {
        for (let i = 0; i < (many ? 95 : 9); i++) {
          const game = db.games[i % db.games.length];
          const d = new Date();
          d.setDate(d.getDate() - (i < 2 ? 0 : i - 1));
          d.setHours(
            [21, 18, 16, 15, 11, 9][i % 6],
            [42, 15, 37, 20, 56, 21][i % 6],
            0,
            0,
          );
          db.history.push({
            id: String(i),
            game_id: game.ID,
            created_at: d.toISOString(),
            note: notes[i % 6],
            count: 3,
            size: [18481700, 15230902, 12131514, 9070210, 3691122, 7719812][
              i % 6
            ],
            uploaded: !!db.repo && i !== 0,
          });
        }
      }
      if (unlinked) db.games[0].Dir = "";
      function backup(game_id, note) {
        db.history.unshift({
          id: "s" + db.history.length,
          game_id,
          created_at: new Date().toISOString(),
          note,
          count: 3,
          size: 123456,
          uploaded: false,
        });
        db.used += 123456;
      }
      window.requests = [];
      window.__TAURI__ = {
        core: {
          invoke: async (name, { request: r }) => {
            if (name !== "dispatch") throw Error("unexpected command");
            window.requests.push(r);
            if (r.action === failure) throw "模拟失败，请重试";
            switch (r.action) {
              case "state":
                break;
              case "pick_folder":
                return reply("picked", "D:\\Games\\Frontier\\SaveGames");
              case "pick_exe":
                return reply("picked", "D:\\Games\\Frontier\\Game.exe");
              case "inspect":
                return reply(
                  "inspected",
                  empty ? { count: 0, size: 0 } : { count: 3, size: 123456 },
                );
              case "candidates":
                return reply("candidates", ["D:\\Games\\Frontier\\Saves"]);
              case "save_game": {
                const g = r.game;
                if (!g.ID) {
                  g.ID = String(db.games.length + 1);
                  db.games.push(g);
                  if (r.first_backup) backup(g.ID, "首次备份");
                } else
                  Object.assign(
                    db.games.find((t) => t.ID === g.ID),
                    g,
                  );
                break;
              }
              case "backup":
                backup(r.id, r.note);
                break;
              case "files":
                return reply(
                  "files",
                  Array.from({ length: many ? 250 : 3 }, (_, i) => ({
                    path:
                      i === 0
                        ? "Profile/player.dat"
                        : i === 1
                          ? "SaveGames/slot1.sav"
                          : "SaveGames/slot" + i + ".sav",
                    hash: "1".repeat(64),
                    size: [123456, 8753324, 9604920][i % 3],
                  })),
                );
              case "verify":
              case "help":
                return { type: "done" };
              case "preview_restore":
                return reply("preview", {
                  add: ["SaveGames/slot2.sav"],
                  replace: ["Profile/player.dat", "SaveGames/slot1.sav"],
                  keep: ["settings.ini"],
                  revision: "confirmed-revision",
                });
              case "restore": {
                const s = db.history.find((s) => s.id === r.id);
                if (
                  r.revision !== "confirmed-revision" ||
                  db.games.find((g) => g.ID === s.game_id).Dir !== r.dir
                )
                  throw "invalid destination";
                backup(s.game_id, "恢复前自动备份");
                break;
              }
              case "favorite": {
                const g = db.games.find((t) => t.ID === r.id);
                g.Star = !g.Star;
                break;
              }
              case "detach": {
                const g = db.games.find((t) => t.ID === r.id);
                g.Dir = "";
                g.Exe = "";
                g.Auto = false;
                g.Star = false;
                break;
              }
              case "sync":
                db.repo = r.repo;
                db.auto_sync = r.auto;
                db.last_sync = new Date().toISOString();
                for (const s of db.history) s.uploaded = true;
                break;
              case "disconnect":
                db.repo = "";
                db.auto_sync = false;
                db.last_sync = "";
                for (const s of db.history) s.uploaded = false;
                break;
              default:
                throw "unhandled " + r.action;
            }
            return reply("state", structuredClone(db));
          },
        },
      };
    },
    options,
  );
  await page.goto("/");
  await page
    .locator(options.populated ? ".openGame" : ".welcome")
    .first()
    .waitFor({ timeout: 5000 });
}
