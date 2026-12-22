<script setup>
import { ref, computed, onMounted, nextTick } from "vue";
import {
  LibraryBig,
  Star,
  History,
  Cloud,
  HardDrive,
  Settings2,
  Plus,
  Search,
  LayoutGrid,
  List,
  ChevronRight,
  ChevronLeft,
  FolderOpen,
  FolderSearch,
  Camera,
  Clock3,
  RotateCcw,
  ArrowUpRight,
  CloudCheck,
  TriangleAlert,
  LoaderCircle,
  X,
  Folder,
  FileCheck,
  RefreshCw,
  CloudDownload,
  Monitor,
} from "lucide-vue-next";
import Scene from "./Scene.vue";
import icon from "./icon.svg";

const api = window.go?.main?.App;
const nav = [
  ["library", "游戏库", LibraryBig],
  ["favorites", "我的收藏", Star],
  ["history", "快照历史", History],
  ["cloud", "云端同步", Cloud],
];
const themes = [
  "暮色哨塔",
  "青山鸟居",
  "霓虹之夜",
  "赤霞山谷",
  "雪峰之巅",
  "星环之城",
];
const state = ref({}),
  page = ref("library"),
  selected = ref(""),
  query = ref(""),
  grid = ref(true);
const modal = ref(""),
  busy = ref(""),
  error = ref(""),
  toast = ref(""),
  dialog = ref(),
  search = ref();
const draft = ref({}),
  note = ref(""),
  scan = ref(null),
  target = ref(),
  files = ref([]),
  backupOnAdd = ref(true);
const repo = ref(""),
  token = ref(""),
  auto = ref(false),
  confirmed = ref(false);
const games = computed(() => state.value.Games || []);
const game = (id) => games.value.find((g) => g.ID === id);
const current = computed(() => game(selected.value));
const title = computed(
  () =>
    current.value?.Name ||
    nav.find((item) => item[0] === page.value)?.[1] ||
    "设置与帮助",
);
const history = computed(() => state.value.History || []);
const match = (t) =>
  (t || "").toLowerCase().includes(query.value.trim().toLowerCase());
const stars = computed(() => games.value.filter((g) => g.Star));
const list = computed(() =>
  (page.value === "favorites" ? stars.value : games.value).filter((g) =>
    match(g.Name),
  ),
);
const filtered = computed(() =>
  history.value.filter((s) =>
    selected.value
      ? s.GameID === selected.value
      : page.value === "history"
        ? match(s.Note) || match(game(s.GameID)?.Name)
        : list.value.some((g) => g.ID === s.GameID),
  ),
);
const overview = computed(
  () => !current.value && ["favorites", "library"].includes(page.value),
);
const rows = computed(() =>
  overview.value ? filtered.value.slice(0, 4) : filtered.value,
);
const uploaded = computed(() => new Set(state.value.Uploaded || []));
const pending = computed(
  () => history.value.filter((s) => !uploaded.value.has(s.ID)).length,
);
const latest = (id) => history.value.find((v) => v.GameID === id);
const running = (g) => !!state.value.Running?.[g.Exe];
function bytes(n = 0) {
  const i = n > 0 ? Math.min(4, Math.floor(Math.log(n) / Math.log(1024))) : 0;
  return (
    Number((n / 1024 ** i).toFixed(1)) + " " + ["B", "KB", "MB", "GB", "TB"][i]
  );
}
function time(v) {
  if (!v) return "尚未备份";
  const d = new Date(v),
    today = new Date();
  const two = (i) => String(i).padStart(2, "0");
  const date =
    d.toDateString() === today.toDateString()
      ? "今天"
      : (today.getFullYear() === d.getFullYear() ? "" : d.getFullYear() + "/") +
        two(d.getMonth() + 1) +
        "/" +
        two(d.getDate());
  return date + " " + two(d.getHours()) + ":" + two(d.getMinutes());
}
let timeout;
function notify(message) {
  toast.value = message;
  clearTimeout(timeout);
  timeout = setTimeout(() => (toast.value = ""), 3500);
}
function close() {
  if (busy.value) return;
  modal.value = "";
  error.value = "";
  dialog.value?.close();
}
async function show(name) {
  error.value = "";
  toast.value = "";
  modal.value = name;
  confirmed.value = false;
  await nextTick();
  if (!dialog.value.open) dialog.value.showModal();
  dialog.value.querySelector("[data-focus]")?.focus();
}
function setCloud() {
  repo.value = state.value.Repo || "";
  token.value = "";
  auto.value = !!state.value.AutoSync;
}
function go(p, id = "") {
  if (busy.value) return;
  close();
  page.value = p;
  selected.value = id;
  query.value = "";
  setCloud();
  document.querySelector("main").scrollTop = 0;
}
async function refresh() {
  if (!api)
    throw new Error("桌面服务不可用，请在 Windows 上运行 SaveGit.exe。");
  state.value = await api.State();
}
async function work(label, fn, message = "", dismiss = true) {
  if (busy.value) return;
  busy.value = label;
  error.value = "";
  try {
    await fn();
    await refresh();
    busy.value = "";
    if (dismiss) close();
    if (message) notify(message);
    return true;
  } catch (e) {
    error.value = String(e?.message || e);
    try {
      await refresh();
    } catch {}
  } finally {
    busy.value = "";
  }
}
onMounted(async () => {
  try {
    await refresh();
    setCloud();
  } catch (e) {
    error.value = String(e);
  }
  window.runtime?.EventsOn("status", async () => {
    try {
      await refresh();
    } catch (e) {
      error.value = String(e);
    }
  });
  window.runtime?.EventsOn("changed", async () => {
    try {
      await refresh();
      if (!state.value.Warning) notify("已自动备份游戏存档");
    } catch (e) {
      error.value = String(e);
    }
  });
  window.runtime?.EventsOn("working", () =>
    notify("正在处理存档，请稍后关闭窗口"),
  );
  addEventListener("keydown", (e) => {
    if (e.ctrlKey && !modal.value) {
      if (e.key === "f") {
        e.preventDefault();
        search.value?.focus();
      }
      if (e.key === "n" && !busy.value) {
        e.preventDefault();
        edit();
      }
    }
  });
});
const matches = ref(null);
async function suggest() {
  try {
    error.value = "";
    matches.value = (await api.Candidates(draft.value.Name)) || [];
  } catch (e) {
    error.value = String(e);
  }
}
async function choose(path) {
  draft.value.Dir = path;
  matches.value = null;
  scan.value = null;
  try {
    scan.value = await api.Inspect(path);
    error.value = "";
  } catch (e) {
    error.value = String(e);
  }
}
function edit(g) {
  matches.value = null;
  draft.value = g
    ? { ...g }
    : {
        ID: "",
        Name: "",
        Dir: "",
        Exe: "",
        Star: false,
        Auto: false,
        Cover: games.value.length % 6,
      };
  scan.value = null;
  backupOnAdd.value = !g;
  show("edit");
}
async function pick(exe = false) {
  try {
    const path = exe ? await api.PickExe() : await api.PickFolder();
    if (!path) return;
    error.value = "";
    if (exe) {
      draft.value.Exe = path;
      draft.value.Auto = true;
    } else {
      draft.value.Dir = path;
      scan.value = null;
    }
    if (!draft.value.Name)
      draft.value.Name = path
        .split(/[\\/]/)
        .pop()
        .replace(/\.exe$/i, "");
    if (!exe) scan.value = await api.Inspect(path);
  } catch (e) {
    error.value = String(e);
  }
}
async function saveGame() {
  const isNew = !draft.value.ID;
  let id,
    created = false;
  const ok = await work(
    "保存游戏",
    async () => {
      id = await api.SaveGame(draft.value);
      draft.value.ID = id;
      created = true;
      if (isNew && backupOnAdd.value) await api.Backup(id, "首次备份");
    },
    isNew ? "游戏已添加" : "游戏设置已保存",
  );
  if (ok && page.value === "settings") go("library");
  if (!ok && created) error.value = "游戏已添加，首次备份失败。" + error.value;
}
function star(g) {
  work("更新收藏", () => api.SaveGame({ ...g, Star: !g.Star }));
}
function backup(g) {
  target.value = g;
  note.value = "";
  show("backup");
}
async function details(s) {
  target.value = s;
  files.value = [];
  await show("details");
  try {
    files.value = await api.Files(s.ID);
  } catch (e) {
    error.value = String(e);
  }
}
async function sync() {
  const ok = await work(
    "正在同步快照",
    () => api.Sync(repo.value.trim(), token.value, auto.value),
    "云端同步完成",
  );
  if (ok) setCloud();
}
async function disconnect() {
  if (await work("断开连接", () => api.Disconnect(), "已移除本机的连接信息"))
    setCloud();
}
function askSync() {
  show("sync");
}
</script>

<template>
  <div class="app-shell">
    <aside>
      <div class="brand"><img :src="icon" alt="" />SaveGit</div>
      <nav>
        <button
          v-for="[key, label, ic] in nav"
          :key="key"
          :class="{ selected: page === key }"
          @click="go(key)"
        >
          <component :is="ic" />{{ label }}
          <small v-if="key === 'library' || key === 'favorites'">{{
            key === "library" ? games.length : stars.length
          }}</small><i
            v-if="key === 'cloud' && state.Repo && pending"
            class="dot"
          ></i>
        </button>
      </nav>
      <div class="bottom">
        <button class="storage" @click="go('cloud')">
          <div class="line"><HardDrive /> 本地存储</div>
          <strong>{{ bytes(state.Used) }}</strong>
          <p>
            {{ history.length }} 个快照 ·
            {{
              state.Repo
                ? pending
                  ? pending + " 个待同步"
                  : "已同步"
                : "未连接云端"
            }}
          </p>
        </button>
        <button
          :class="{ selected: page === 'settings' }"
          @click="go('settings')"
        >
          <Settings2 /> 设置与帮助
        </button>
      </div>
    </aside>
    <main>
      <div class="wrap">
        <header>
          <button
            v-if="current"
            class="square"
            aria-label="返回"
            @click="go(page)"
          >
            <ChevronLeft />
          </button>
          <h1 :title="title">{{ title }}</h1>
          <template v-if="overview || page === 'history'">
            <label v-if="games.length" class="search"
              ><Search /><input
                v-model="query"
                ref="search"
                :placeholder="
                  page === 'history' ? '搜索游戏或备注' : '搜索游戏'
                " /><button v-if="query" aria-label="清空" @click="query = ''">
                <X /></button
            ></label>
            <button
              v-if="overview && games.length"
              class="primary"
              @click="edit()"
            >
              <Plus />添加游戏
            </button>
          </template>
          <template v-else-if="current"
            ><button class="soft" @click="edit(current)">
              <Settings2 />游戏设置</button
            ><button
              v-if="current.Dir"
              class="primary"
              @click="backup(current)"
            >
              <Camera />立即备份
            </button></template
          >
        </header>
        <div v-if="!modal && error" role="alert" class="problem">
          <TriangleAlert />{{ error }}<button @click="error = ''"><X /></button>
        </div>
        <div v-if="state.Warning" class="problem">
          <TriangleAlert />{{ state.Warning }}
        </div>
        <template v-if="overview && page === 'library' && !games.length">
          <div class="welcome">
            <Scene wide />
            <div class="heroText">
              <h2>每次冒险，都有存档。</h2>
              <p>把游戏进度保存为快照，随时回到喜欢的时刻。</p>
              <button @click="edit()"><Plus />添加游戏</button>
            </div>
          </div>
          <h2 class="section-title">快速开始</h2>
          <div class="panel">
            <button class="row" @click="go('cloud')">
              <span class="tile"><CloudDownload /></span
              ><span
                ><b>从 GitHub 导入</b>
                <p>连接你的私有仓库，找回其他设备上的存档快照</p></span
              ><ChevronRight />
            </button>
            <button class="row" @click="show('guide')">
              <span class="tile mint"><FolderSearch /></span
              ><span
                ><b>找到游戏存档</b>
                <p>查看常见保存位置和查找方法</p></span
              ><ChevronRight />
            </button>
            <button class="row" @click="show('auto')">
              <span class="tile purple"><Clock3 /></span
              ><span
                ><b>了解自动备份</b>
                <p>退出游戏后，自动保存一份新的进度</p></span
              ><ChevronRight />
            </button>
          </div>
        </template>
        <template v-else-if="overview">
          <div class="heading">
            <h2>
              {{ page === "library" ? "全部游戏" : "已收藏" }}
              <span>{{ list.length }}</span>
            </h2>
            <div class="switcher">
              <button
                title="网格视图"
                :class="{ on: grid }"
                @click="grid = true"
              >
                <LayoutGrid /></button
              ><button
                title="列表视图"
                :class="{ on: !grid }"
                @click="grid = false"
              >
                <List />
              </button>
            </div>
          </div>
          <div v-if="list.length" :class="grid ? 'cards' : 'panel compact'">
            <article v-for="g in list" :key="g.ID">
              <button class="openGame" @click="go(page, g.ID)">
                <div class="cover"><Scene :kind="g.Cover" /></div>
                <div class="gameName">
                  <b>{{ g.Name }}</b>
                  <p>
                    {{
                      g.Dir ? time(latest(g.ID)?.CreatedAt) : "待关联本地目录"
                    }}
                  </p>
                </div>
                <CloudCheck
                  v-if="uploaded.has(latest(g.ID)?.ID)"
                  class="green"
                  aria-label="已同步"
                /><HardDrive v-else class="muted" aria-label="本地" />
              </button>
              <button
                v-if="g.Dir"
                class="favorite"
                :aria-label="g.Star ? '取消收藏' : '收藏'"
                @click="star(g)"
              >
                <Star :fill="g.Star ? 'currentColor' : 'none'" />
              </button>
              <button v-if="g.Dir" class="take" @click="backup(g)">
                <Camera />备份
              </button>
              <button v-else class="take" @click="edit(g)">关联目录</button>
            </article>
          </div>
          <div v-else class="empty">
            <Star v-if="!query" /><Search v-else />
            <h2>{{ query ? "没有找到相关游戏" : "还没有收藏" }}</h2>
            <p>
              {{
                query
                  ? "尝试其他关键词"
                  : "点击游戏封面上的星标，即可在这里快速访问。"
              }}
            </p>
          </div>
        </template>
        <template v-if="current">
          <div class="banner">
            <Scene wide :kind="current.Cover" />
            <div>
              <strong>{{ filtered.length }} 个快照</strong>
              <p class="line">
                <Folder />{{
                  current.Dir || "先关联存档目录，再选择快照恢复。"
                }}
              </p>
              <p class="line">
                <Monitor />{{
                  running(current)
                    ? "游戏运行中"
                    : current.Auto
                      ? "退出游戏时自动备份"
                      : "手动备份"
                }}
              </p>
            </div>
          </div>
          <button v-if="!current.Dir" class="primary" @click="edit(current)">
            关联本机文件夹
          </button>
        </template>
        <template
          v-if="
            (overview && list.length && rows.length) ||
            current ||
            page === 'history'
          "
        >
          <div class="heading" v-if="page !== 'history' || current">
            <h2>{{ current ? "快照历史" : "最近快照" }}</h2>
            <button class="link" v-if="!current" @click="go('history')">
              查看全部 <ChevronRight />
            </button>
          </div>
          <div v-if="!rows.length" class="empty">
            <History />
            <h2>{{ query ? "没有匹配的快照" : "暂无快照" }}</h2>
            <p>手动或自动备份后，快照就会显示在这里。</p>
          </div>
          <div v-else class="panel">
            <button
              v-for="s of rows"
              :key="s.ID"
              class="row hist"
              @click="details(s)"
            >
              <div class="thumb">
                <Scene :kind="game(s.GameID)?.Cover || 0" />
              </div>
              <span
                ><b>{{
                  current ? s.Note || "手动备份" : game(s.GameID)?.Name
                }}</b>
                <p>
                  {{
                    current
                      ? time(s.CreatedAt) + " · " + s.Count + " 个文件"
                      : s.Note || "手动备份"
                  }}
                </p></span
              >
              <small v-if="!current">{{ time(s.CreatedAt) }}</small><small>{{
                bytes(s.Size)
              }}</small>
              <CloudCheck
                v-if="uploaded.has(s.ID)"
                class="green"
                aria-label="已同步"
              /><HardDrive v-else class="muted" aria-label="本地" />
              <ChevronRight />
            </button>
          </div>
        </template>
        <template v-if="page === 'cloud'">
          <div class="summary panel">
            <div class="tile"><Cloud /></div>
            <div>
              <h2>{{ state.Repo || "连接 GitHub 私有仓库" }}</h2>
              <p>
                {{
                  state.LastSync
                    ? "上次同步 " +
                      time(state.LastSync) +
                      " · " +
                      pending +
                      " 个待同步"
                    : "将快照保存在你自己的 GitHub 账号中，换机时可重新下载。"
                }}
              </p>
            </div>
          </div>
          <h2 class="section-title">连接设置</h2>
          <form class="panel pad" @submit.prevent="askSync">
            <label
              >专用私有仓库<button
                type="button"
                class="link"
                @click="api.Help('repo')"
              >
                创建仓库<ArrowUpRight /></button
              ><input
                v-model="repo"
                required
                placeholder="用户名/仓库名，例如 player/my-saves"
                autocomplete="off"
            /></label>
            <p>
              仅支持非 Fork 的私有仓库。首次使用请选择空仓库或仅含 README.md
              的仓库。
            </p>
            <label
              >访问令牌<button
                type="button"
                class="link"
                @click="api.Help('token')"
              >
                申请令牌<ArrowUpRight /></button
              ><input
                type="password"
                autocomplete="new-password"
                v-model="token"
                :required="!state.Repo || repo !== state.Repo"
                :placeholder="
                  state.Repo && repo === state.Repo
                    ? '已使用 Windows 加密保存，留空沿用'
                    : 'GitHub fine-grained personal access token'
                "
            /></label>
            <p>
              只为该仓库授予 Contents 读写权限。令牌通过 Windows DPAPI
              加密保存在本机。
            </p>
            <label class="toggle"
              ><input
                type="checkbox"
                v-model="auto"
              />创建快照后自动同步整个快照库</label
            >
            <div class="actions">
              <button
                v-if="state.Repo"
                type="button"
                class="danger"
                @click="show('disconnect')"
              >
                断开连接</button
              ><button class="primary">
                <RefreshCw />{{ state.Repo ? "保存并同步" : "连接并同步" }}
              </button>
            </div>
          </form>
        </template>
        <template v-if="page === 'settings'">
          <div class="summary panel">
            <img :src="icon" />
            <div>
              <h2>SaveGit</h2>
              <p>版本 0.1.0 · Windows x64 · MIT</p>
            </div>
            <button class="link" @click="api.Help('source')">
              查看源码<ArrowUpRight />
            </button>
          </div>
          <h2 class="section-title">存储与备份</h2>
          <div class="panel">
            <div class="row">
              <span class="tile"><HardDrive /></span
              ><span
                ><b>本地快照库 · {{ bytes(state.Used) }}</b>
                <p class="path">{{ state.Root }}</p></span
              >
            </div>
            <button class="row" @click="go('cloud')">
              <span class="tile"><Cloud /></span
              ><span
                ><b>云端同步</b>
                <p>{{ state.Repo || "尚未连接 GitHub" }}</p></span
              ><ChevronRight />
            </button>
            <button class="row" @click="show('guide')">
              <span class="tile mint"><FolderSearch /></span
              ><span><b>如何找到存档文件夹？</b></span
              ><ChevronRight />
            </button>
            <button class="row" @click="show('auto')">
              <span class="tile purple"><Clock3 /></span
              ><span><b>如何自动备份？</b></span
              ><ChevronRight />
            </button>
          </div>
          <p class="foot">
            本地存储统计为去重后的文件内容大小。历史版本不会自动清理，建议定期检查剩余磁盘空间。
          </p>
        </template>
      </div>
    </main>

    <dialog ref="dialog" @cancel.prevent="close">
      <button
        class="dismiss square"
        type="button"
        aria-label="关闭"
        @click="close"
      >
        <X />
      </button>
      <template v-if="modal === 'edit'">
        <h2>{{ draft.ID ? "游戏设置" : "添加游戏" }}</h2>
        <form @submit.prevent="saveGame" class="edit">
          <label
            >游戏名称<input
              data-focus
              v-model.trim="draft.Name"
              @input="matches = null"
              maxlength="90"
              required
              placeholder="输入游戏名称"
          /></label>
          <label
            >存档文件夹<button
              type="button"
              class="link"
              v-if="draft.Name.length >= 2"
              @click="suggest"
            >
              <FolderSearch />按名称查找
            </button>
            <div class="pick">
              <input
                v-model.trim="draft.Dir"
                @input="scan = null"
                required
                placeholder="只选择这款游戏的存档子目录"
              /><button class="soft" type="button" @click="pick(false)">
                <FolderOpen />浏览
              </button>
            </div></label
          >
          <div class="candidates" v-if="matches">
            <p v-if="!matches.length">
              常见位置没有同名文件夹，请尝试英文名，或手动浏览。
            </p>
            <template v-else>
              <p>以下是按目录名匹配的候选位置，请核对后选择。</p>
              <button
                v-for="path in matches"
                :key="path"
                type="button"
                @click="choose(path)"
              >
                <Folder />{{ path }}
              </button>
            </template>
          </div>
          <p>
            {{
              scan ? scan.Count + " 个文件 · " + bytes(scan.Size) + "。" : ""
            }}将包含该目录内的所有文件，请确认没有私人资料。
          </p>
          <label
            >游戏程序 <small>选填</small>
            <div class="pick">
              <input
                v-model.trim="draft.Exe"
                placeholder="选择实际运行的 .exe，启用进程检测"
              /><button type="button" class="soft" @click="pick(true)">
                浏览
              </button>
            </div></label
          >
          <label class="toggle" v-if="draft.Exe"
            ><input
              type="checkbox"
              v-model="draft.Auto"
            />退出游戏后自动备份（需保持 SaveGit 运行）</label
          >
          <div class="field">
            游戏封面
            <div class="covers">
              <button
                type="button"
                v-for="(name, i) in themes"
                :key="i"
                :class="{ chosen: i === draft.Cover }"
                :title="name"
                :aria-label="name"
                @click="draft.Cover = i"
              >
                <Scene :kind="i" />
              </button>
            </div>
          </div>
          <label v-if="!draft.ID" class="toggle"
            ><input
              v-model="backupOnAdd"
              type="checkbox"
            />立即创建首次备份（请先退出游戏）</label
          >
          <p v-if="state.AutoSync">
            自动同步已启用，新快照将上传至 {{ state.Repo }}。
          </p>
          <div class="actions">
            <button
              v-if="current?.Dir"
              class="danger"
              type="button"
              @click="show('detach')"
            >
              取消关联
            </button>
            <button type="button" @click="close">取消</button>
            <button class="primary">
              {{ draft.ID ? "保存" : "添加游戏" }}
            </button>
          </div>
        </form>
      </template>
      <template v-if="modal === 'backup'">
        <h2>创建快照</h2>
        <p>
          {{ target.Name }} · 请确认已退出游戏。{{
            state.AutoSync ? "备份后会自动同步所有快照。" : ""
          }}
        </p>
        <form
          @submit.prevent="
            work(
              '正在备份',
              () => api.Backup(target.ID, note),
              '已创建本地快照',
            )
          "
        >
          <label
            >快照备注 <small>选填</small
            ><input
              data-focus
              v-model="note"
              maxlength="200"
              placeholder="例如：进入最终章之前"
          /></label>
          <div class="actions">
            <button type="button" @click="close">取消</button
            ><button class="primary">立即备份</button>
          </div>
        </form>
      </template>
      <template v-if="modal === 'details' || modal === 'restore'">
        <h2>{{ modal === "details" ? "快照详情" : "确认恢复快照" }}</h2>
        <h3>
          {{ game(target.GameID)?.Name }} · {{ target.Note || "手动备份" }}
        </h3>
        <p>
          {{ new Date(target.CreatedAt).toLocaleString("zh-CN") }} ·
          {{ target.Count }} 个文件 · {{ bytes(target.Size) }} ·
          {{ uploaded.has(target.ID) ? "已同步" : "本地快照" }}
        </p>
        <div v-if="modal === 'details'" class="files">
          <div v-for="f in files" :key="f.path">
            <span class="path">{{ f.path }}</span><small>{{
              bytes(f.size)
            }}</small>
          </div>
        </div>
        <template v-else>
          <div class="caution">
            将写入
            <strong class="path">{{
              game(target.GameID).Dir
            }}</strong>。现有文件将先自动备份，随后覆盖同名文件，保留目录中其他文件。
          </div>
          <label class="toggle"
            ><input
              v-model="confirmed"
              type="checkbox"
            />我已退出游戏并确认恢复目录</label
          >
        </template>
        <div class="actions">
          <button
            v-if="modal === 'details'"
            @click="
              work(
                '正在校验',
                () => api.Verify(target.ID),
                '完整性校验通过',
                false,
              )
            "
          >
            <FileCheck />校验快照
          </button>
          <button v-else @click="show('details')">返回</button>
          <button
            class="primary"
            v-if="!game(target.GameID).Dir"
            @click="edit(game(target.GameID))"
          >
            关联本机目录
          </button>
          <button
            class="primary"
            v-else-if="modal === 'details'"
            :disabled="!files.length"
            @click="show('restore')"
          >
            <RotateCcw />恢复此快照
          </button>
          <button
            class="primary"
            v-else
            :disabled="!confirmed"
            @click="
              work(
                '正在恢复',
                () => api.Restore(target.ID, game(target.GameID).Dir),
                '已恢复存档，请在游戏内检查进度',
              )
            "
          >
            确认恢复
          </button>
        </div>
      </template>
      <template v-if="modal === 'sync'">
        <h2>同步整个快照库</h2>
        <p class="explain">
          将把本机全部 {{ history.length }} 份快照（包括已取消关联的游戏）上传至
          <b class="path">{{
            repo
          }}</b>，并从该仓库导入其他快照。不会自动写入游戏目录。
        </p>
        <div class="caution">
          远端存档、文件名和备注以明文保存。请使用自己的私有专用仓库，单个文件不能超过
          100 MiB。
        </div>
        <div class="actions">
          <button @click="close">取消</button
          ><button class="primary" @click="sync">开始同步</button>
        </div>
      </template>
      <template v-if="modal === 'disconnect' || modal === 'detach'">
        <h2>
          {{
            modal === "disconnect" ? "断开 GitHub 连接？" : "取消关联这款游戏？"
          }}
        </h2>
        <p class="explain">
          {{
            modal === "disconnect"
              ? "会删除本机保存的仓库地址和令牌。本地与云端快照都会保留。"
              : "将停止自动备份并移除本机路径。原存档及快照都会保留，有快照的游戏仍可重新关联。"
          }}
        </p>
        <div class="actions">
          <button @click="close">取消</button
          ><button
            class="primary"
            @click="
              modal === 'disconnect'
                ? disconnect()
                : work(
                    '正在取消关联',
                    () => api.Detach(current.ID),
                    '已取消关联',
                  ).then((ok) => ok && go('library'))
            "
          >
            确认
          </button>
        </div>
      </template>
      <template v-if="modal === 'guide' || modal === 'auto'">
        <h2>{{ modal === "guide" ? "找到游戏存档" : "自动备份" }}</h2>
        <div class="instructions" v-if="modal === 'guide'">
          <p>
            在「添加游戏」中输入游戏名，点击「按名称查找」，确认目录后再添加。若未找到，先在游戏里手动保存一次，然后退出。按
            Win + R，逐个输入下列位置，按修改时间排序。
          </p>
          <code
            >%USERPROFILE%\\Saved Games<br />%USERPROFILE%\\Documents\\My
            Games<br />%APPDATA%<br />%LOCALAPPDATA%<br />%USERPROFILE%\\AppData\\LocalLow<br />%PUBLIC%\\Documents</code
          >
          <p>
            查找以游戏名或开发商命名的子目录，也可以检查游戏安装目录下的 Save 或
            Saves。只添加确定属于此游戏的存档目录。
          </p>
        </div>
        <div v-else class="instructions">
          <p>
            在「添加游戏」或「游戏设置」中选择游戏实际运行的 EXE
            文件，勾选「退出游戏后自动备份」。不要选择启动器或快捷方式。
          </p>
          <p>
            保持 SaveGit 运行，可最小化窗口。检测到游戏连续退出约 5
            秒后，会创建一份本地快照。关闭本程序后不再监测。
          </p>
          <p>
            在「云端同步」中启用自动同步后，每次手动或退出时备份都会尝试上传。网络中断时保留本地版本，可在联网后手动同步。
          </p>
        </div>
        <div class="actions">
          <button class="primary" @click="close">知道了</button>
        </div>
      </template>
      <div v-if="modal && error" class="problem" role="alert">
        <TriangleAlert />{{ error }}
      </div>
      <div v-if="modal && busy" class="working">
        <LoaderCircle class="spin" />{{ busy }}
      </div>
      <div v-if="modal && toast" class="notice" role="status">{{ toast }}</div>
    </dialog>
    <div v-if="!modal && busy" class="working">
      <LoaderCircle class="spin" />{{ busy }}
    </div>
    <div v-if="!modal && toast" class="notice" role="status">{{ toast }}</div>
  </div>
</template>
