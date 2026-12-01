<script setup lang="ts">
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { computed, onBeforeUnmount, onMounted, provide, reactive, ref, watch } from "vue";
import { api, errText, KERNEL_RELEASES_URL, REPO_URL, type PathTarget } from "./api";
import { historyKey } from "./history";
import Icon from "./components/Icon.vue";
import ProfileEditor from "./components/ProfileEditor.vue";
import ProfileTable from "./components/ProfileTable.vue";
import SettingsDrawer from "./components/SettingsDrawer.vue";
import type { ImportReport, OrphanDir, Profile, RowAction, Runtime, Snapshot, SortKey, Toast } from "./types";

const snap = ref<Snapshot | null>(null);
const rt = ref<Runtime | null>(null);

// ---------- 提示 ----------
interface ToastItem extends Toast {
  id: number;
}
const toasts = ref<ToastItem[]>([]);
let toastSeq = 0;
function toast(kind: Toast["kind"], text: string) {
  if (toasts.value.some((t) => t.kind === kind && t.text === text)) return;
  if (toasts.value.length >= 4) toasts.value.shift();
  const id = ++toastSeq;
  toasts.value.push({ id, kind, text });
  if (kind === "info") window.setTimeout(() => dismiss(id), 4000);
}
function dismiss(id: number) {
  toasts.value = toasts.value.filter((t) => t.id !== id);
}
async function attempt<T>(fn: () => Promise<T>): Promise<T | undefined> {
  try {
    return await fn();
  } catch (e) {
    toast("error", errText(e));
    return undefined;
  }
}

// ---------- 数据 ----------
async function loadSnapshot() {
  await attempt(async () => {
    snap.value = await api.snapshot();
  });
}

// 输入历史：编辑环境和设置里的输入框共用，删掉一条后立刻以后端返回的为准。
provide(historyKey, {
  history: computed(() => snap.value?.history ?? {}),
  forget: async (field, value) => {
    const history = await attempt(() => api.forgetHistory(field, value));
    if (history && snap.value) snap.value.history = history;
  },
});

let inflight = false;
async function refreshRuntime() {
  if (inflight) return;
  inflight = true;
  try {
    rt.value = await api.runtime();
  } catch (e) {
    toast("error", errText(e));
  } finally {
    inflight = false;
  }
}

let timer: number | undefined;
let disposed = false;
const unlisten: UnlistenFn[] = [];
onMounted(async () => {
  await loadSnapshot();
  await refreshRuntime();
  if (disposed) return;
  timer = window.setInterval(() => {
    if (document.visibilityState === "visible") refreshRuntime();
  }, 2000);
  const u1 = await listen<Toast>("toast", (e) => toast(e.payload.kind, e.payload.text));
  const u2 = await listen("store-changed", () => {
    loadSnapshot();
    refreshRuntime();
  });
  if (disposed) {
    u1();
    u2();
    return;
  }
  unlisten.push(u1, u2);
  document.addEventListener("keydown", onGlobalKey);
});
onBeforeUnmount(() => {
  disposed = true;
  window.clearInterval(timer);
  unlisten.forEach((u) => u());
  document.removeEventListener("keydown", onGlobalKey);
});

// ---------- 分组与筛选 ----------
const profiles = computed(() => snap.value?.profiles ?? []);
const groups = computed(() =>
  [...new Set(profiles.value.map((p) => p.group).filter(Boolean))].sort((a, b) => a.localeCompare(b, "zh-CN")),
);
const hasUngrouped = computed(() => groups.value.length > 0 && profiles.value.some((p) => !p.group));
/** null 为全部，空字符串为未分组。 */
const group = ref<string | null>(null);
const onlyRunning = ref(false);
const query = ref("");
const sortKey = ref<SortKey>("name");
const sortDir = ref<1 | -1>(1);

watch([groups, hasUngrouped], ([gs, ungrouped]) => {
  if (group.value && !gs.includes(group.value)) group.value = null;
  else if (group.value === "" && !ungrouped) group.value = null;
});

const countIn = (g: string | null) =>
  g === null ? profiles.value.length : profiles.value.filter((p) => p.group === g).length;

const runningCount = computed(
  () => profiles.value.filter((p) => rt.value?.statuses[p.id]?.state === "running").length,
);

function stateRank(id: string): number {
  const st = rt.value?.statuses[id]?.state ?? "stopped";
  if (st === "running") return 0;
  if (st === "foreign") return 1;
  return 2;
}

const visible = computed(() => {
  const q = query.value.trim().toLowerCase();
  const list = profiles.value.filter(
    (p) =>
      (group.value === null || p.group === group.value) &&
      (!onlyRunning.value || rt.value?.statuses[p.id]?.state === "running") &&
      (!q ||
        [p.name, p.group, p.notes, String(p.seed), p.proxy, p.timezone, p.lang]
          .some((v) => v.toLowerCase().includes(q))),
  );
  const dir = sortDir.value;
  return list.sort((a, b) => {
    if (sortKey.value === "state") {
      return (stateRank(a.id) - stateRank(b.id)) * dir || a.name.localeCompare(b.name, "zh-CN");
    }
    if (sortKey.value === "seed") return (a.seed - b.seed) * dir;
    if (sortKey.value === "lastLaunchedAt") return ((a.lastLaunchedAt ?? 0) - (b.lastLaunchedAt ?? 0)) * dir;
    return a.name.localeCompare(b.name, "zh-CN") * dir;
  });
});

function setSort(k: SortKey) {
  if (sortKey.value === k) sortDir.value = sortDir.value === 1 ? -1 : 1;
  else {
    sortKey.value = k;
    sortDir.value = k === "lastLaunchedAt" ? -1 : 1;
  }
}

const listTitle = computed(() =>
  group.value === null ? "全部环境" : group.value === "" ? "未分组" : group.value,
);

// ---------- 内核状态 ----------
type Level = "ok" | "warn" | "error";

const kernelState = computed<{ level: Level; text: string }>(() => {
  const s = snap.value?.settings;
  const k = rt.value?.kernel;
  if (!s || !k) return { level: "warn", text: "检查中" };
  if (!s.kernelPath) return { level: "error", text: "未设置" };
  if (!k.exists) return { level: "error", text: "文件不存在" };
  return { level: "ok", text: k.version ?? "版本未知" };
});

interface Alert {
  key: string;
  level: "error" | "warn";
  text: string;
  actions?: { label: string; run: () => void }[];
}

const alerts = computed<Alert[]>(() => {
  const out: Alert[] = [];
  const s = snap.value;
  const r = rt.value;
  if (!s) return out;
  if (s.loadError) {
    out.push({
      key: "load",
      level: "error",
      text: `${s.loadError}。为免覆盖原文件，现在的修改都不会保存；修好或删掉这个文件后重开本程序。`,
      actions: [{ label: "打开配置文件", run: () => reveal("config") }],
    });
  }
  const hasCustomKernel = s.profiles.some((p) => p.kernelPath.trim() !== "");
  if (!s.settings.kernelPath) {
    out.push({
      key: "kernel",
      level: hasCustomKernel ? "warn" : "error",
      text: hasCustomKernel
        ? "还没设置全局内核，仅单独指定了内核的环境可启动。"
        : "还没设置内核，环境都无法启动。请先下载 fingerprint-chromium 并在设置中选择 chrome.exe。",
      actions: [
        { label: "下载内核", run: () => openExternal(KERNEL_RELEASES_URL) },
        { label: "去设置", run: () => (settingsOpen.value = true) },
      ],
    });
  } else if (r && !r.kernel.exists) {
    out.push({
      key: "kernel",
      level: "error",
      text: `内核文件不存在：${s.settings.kernelPath}`,
      actions: [{ label: "去设置", run: () => (settingsOpen.value = true) }],
    });
  }
  return out;
});

const orphans = computed<OrphanDir[]>(() => snap.value?.orphans ?? []);
const orphansExpanded = ref<boolean | null>(null);
const showOrphansList = computed(() => orphansExpanded.value ?? orphans.value.length <= 4);

// ---------- 启动、切换、关闭 ----------
const busy = reactive<Record<string, "launch" | "close">>({});
const busyTimers = new Map<string, number>();

function markBusy(id: string, kind: "launch" | "close") {
  busy[id] = kind;
  window.clearTimeout(busyTimers.get(id));
  // 进程出现或退出要等一会儿；最多等 8 秒，之后以实际状态为准。
  busyTimers.set(id, window.setTimeout(() => delete busy[id], 8000));
}

function clearBusy(id: string) {
  delete busy[id];
  window.clearTimeout(busyTimers.get(id));
  busyTimers.delete(id);
}

watch(rt, (r) => {
  if (!r) return;
  for (const [id, kind] of Object.entries(busy)) {
    const st = r.statuses[id]?.state ?? "stopped";
    if ((kind === "launch" && st !== "stopped") || (kind === "close" && st === "stopped")) clearBusy(id);
  }
});

async function launch(p: Profile) {
  const wasRunning = rt.value?.statuses[p.id]?.state === "running";
  if (!wasRunning) markBusy(p.id, "launch");
  try {
    const outcome = await api.launch(p.id);
    if (outcome === "newWindow") toast("info", `「${p.name}」已在运行但没有窗口，已让它开一个新窗口`);
    if (outcome === "launched") loadSnapshot();
    window.setTimeout(() => refreshRuntime(), 700);
  } catch (e) {
    clearBusy(p.id);
    toast("error", `「${p.name}」没有启动：${errText(e)}`);
  }
}

async function closeProfile(p: Profile) {
  markBusy(p.id, "close");
  try {
    await api.close(p.id);
    window.setTimeout(() => refreshRuntime(), 700);
  } catch (e) {
    clearBusy(p.id);
    toast("error", errText(e));
  }
}

// ---------- 编辑 ----------
const editing = ref<Profile | null>(null);
const settingsOpen = ref(false);

async function newProfile() {
  const d = await attempt(api.newDraft);
  if (d) editing.value = d;
}

async function adopt(o: OrphanDir) {
  const d = await attempt(() => api.adoptDraft(o.path));
  if (d) editing.value = d;
}

function onSaved(p: Profile) {
  editing.value = null;
  toast("info", `已保存「${p.name}」`);
  loadSnapshot();
  refreshRuntime();
}

function onDeleted() {
  const name = editing.value?.name;
  editing.value = null;
  toast("info", `已删除「${name}」`);
  loadSnapshot();
}

function onSettingsSaved() {
  settingsOpen.value = false;
  toast("info", "设置已保存");
  loadSnapshot();
  refreshRuntime();
}

const forceKillTarget = ref<Profile | null>(null);
const forceKilling = ref(false);

async function confirmForceKill() {
  const p = forceKillTarget.value;
  if (!p || forceKilling.value) return;
  forceKilling.value = true;
  markBusy(p.id, "close");
  try {
    await api.forceClose(p.id);
    forceKillTarget.value = null;
    toast("info", `已强制结束「${p.name}」的浏览器进程`);
    window.setTimeout(() => refreshRuntime(), 500);
  } catch (e) {
    clearBusy(p.id);
    toast("error", errText(e));
  } finally {
    forceKilling.value = false;
  }
}

function showImportReport(report: ImportReport, noun: string) {
  if (report.imported.length) toast("info", `导入了 ${report.imported.length} 个环境：${report.imported.join("、")}`);
  if (report.skipped.length === 1) {
    toast("error", `${report.skipped[0].file} 没有导入：${report.skipped[0].reason}`);
  } else if (report.skipped.length > 1) {
    const summary = report.skipped
      .slice(0, 3)
      .map((s) => `${s.file.split(/[\\/]/).pop()}（${s.reason}）`)
      .join("；");
    const more = report.skipped.length > 3 ? ` 等共 ${report.skipped.length} 项` : "";
    toast("error", `有 ${report.skipped.length} 个${noun}没有导入：${summary}${more}`);
  }
  if (!report.imported.length && !report.skipped.length) {
    toast("info", "备份文件里没有可导入的环境");
  }
}

function onBackupExported(count: number) {
  toast("info", `已导出 ${count} 个环境的配置备份`);
}

function onBackupImported(report: ImportReport) {
  showImportReport(report, "环境");
  loadSnapshot();
  refreshRuntime();
}

async function openExternal(url: string) {
  await attempt(() => api.openExternal(url));
}

async function rowAction(action: RowAction, p: Profile) {
  if (action === "clone") {
    const d = await attempt(() => api.cloneDraft(p.id));
    if (d) editing.value = d;
  } else if (action === "copy") {
    await attempt(async () => {
      await navigator.clipboard.writeText(await api.previewCommand(p));
      toast("info", `已复制「${p.name}」的启动命令`);
    });
  } else if (action === "openDir") {
    await attempt(() => api.openPath("profile", p.id));
  } else if (action === "shortcut") {
    const lnk = await attempt(() => api.createShortcut(p.id));
    if (lnk) toast("info", `已创建桌面快捷方式：${lnk}`);
  } else if (action === "forceClose") {
    forceKillTarget.value = p;
  }
}

async function importBats() {
  const picked = await open({
    multiple: true,
    title: "选择要导入的启动脚本",
    filters: [{ name: "启动脚本", extensions: ["bat", "cmd"] }],
  });
  if (!picked) return;
  const report = await attempt(() => api.importBats(Array.isArray(picked) ? picked : [picked]));
  if (!report) return;
  showImportReport(report, "脚本");
  loadSnapshot();
  refreshRuntime();
}

async function reveal(target: PathTarget) {
  await attempt(() => api.openPath(target));
}

// ---------- 搜索与快捷键 ----------
const search = ref<HTMLInputElement>();

function clearSearch() {
  query.value = "";
  search.value?.focus();
}

function onSearchEsc() {
  if (query.value) query.value = "";
  else search.value?.blur();
}

function onGlobalKey(e: KeyboardEvent) {
  if (forceKillTarget.value) {
    if (e.key === "Escape") {
      e.preventDefault();
      forceKillTarget.value = null;
    }
    return;
  }
  if (editing.value || settingsOpen.value || e.altKey || e.metaKey || !e.ctrlKey) return;
  const k = e.key.toLowerCase();
  if (k === "f") {
    e.preventDefault();
    search.value?.focus();
    search.value?.select();
  } else if (k === "n") {
    e.preventDefault();
    newProfile();
  } else if (k === "," && !e.shiftKey) {
    e.preventDefault();
    settingsOpen.value = true;
  }
}
</script>

<template>
  <div class="shell">
    <nav class="rail" aria-label="分组与目录">
      <div class="brand">
        <svg class="mark" viewBox="0 0 512 512" aria-hidden="true">
          <g fill="none" stroke="currentColor" stroke-width="30" stroke-linecap="round">
            <path d="M150 330c-12-28-18-58-18-90 0-69 56-124 124-124s124 55 124 124" />
            <path d="M196 380c-15-38-24-86-24-140 0-46 38-84 84-84s84 38 84 84c0 30-4 58-10 84" />
            <path d="M256 200c22 0 40 18 40 40 0 62-14 118-38 166" />
            <path d="M216 240c0 58 12 110 34 154" />
          </g>
        </svg>
        <span>指纹环境</span>
      </div>

      <div class="status-block">
        <button type="button" class="status-line" title="内核设置（Ctrl+,）" @click="settingsOpen = true">
          <span :class="['dot', kernelState.level]" />
          <span class="status-label">内核</span>
          <span
            class="status-value"
            :class="{ mono: kernelState.level === 'ok' }"
            :title="snap?.settings.kernelPath || undefined"
          >
            {{ kernelState.text }}
          </span>
        </button>
      </div>

      <h2 class="rail-heading">分组</h2>
      <div class="plates">
        <button type="button" :class="['plate', { on: group === null }]" :aria-pressed="group === null" @click="group = null">
          <span>全部</span><span class="mono">{{ countIn(null) }}</span>
        </button>
        <button
          v-for="g in groups"
          :key="g"
          type="button"
          :class="['plate', { on: group === g }]"
          :aria-pressed="group === g"
          @click="group = g"
        >
          <span class="plate-name">{{ g }}</span><span class="mono">{{ countIn(g) }}</span>
        </button>
        <button v-if="hasUngrouped" type="button" :class="['plate', { on: group === '' }]" :aria-pressed="group === ''" @click="group = ''">
          <span>未分组</span><span class="mono">{{ countIn("") }}</span>
        </button>
      </div>

      <div class="rail-foot">
        <h2 class="rail-heading">目录</h2>
        <button type="button" class="rail-link" @click="reveal('kernel')"><Icon name="chip" />内核目录</button>
        <button type="button" class="rail-link" @click="reveal('profilesRoot')"><Icon name="folder" />环境根目录</button>
        <button type="button" class="rail-link" @click="reveal('config')"><Icon name="file" />配置文件</button>
        <button type="button" class="rail-link settings" title="Ctrl+," @click="settingsOpen = true"><Icon name="sliders" />设置</button>
        <button
          v-if="snap?.appVersion"
          type="button"
          class="rail-ver mono"
          title="打开 GitHub 项目主页"
          @click="openExternal(REPO_URL)"
        >
          v{{ snap.appVersion }}
        </button>
      </div>
    </nav>

    <main class="main">
      <header class="topbar">
        <h1>{{ listTitle }}<span class="count mono">{{ visible.length }}</span></h1>
        <label class="search">
          <Icon name="search" />
          <span class="sr-only">搜索环境</span>
          <input
            ref="search"
            v-model="query"
            class="input"
            :class="{ 'has-clear': !!query }"
            type="text"
            placeholder="搜索名称、分组、备注、种子、代理（Ctrl+F）"
            @keydown.escape="onSearchEsc"
          />
          <button
            v-if="query"
            class="search-clear"
            type="button"
            title="清除搜索（Esc）"
            aria-label="清除搜索"
            @click="clearSearch"
          >
            <Icon name="x" :size="12" />
          </button>
        </label>
        <button
          type="button"
          class="btn sm running-filter"
          :class="{ on: onlyRunning }"
          :aria-pressed="onlyRunning"
          title="只显示正在运行的环境"
          @click="onlyRunning = !onlyRunning"
        >
          在用 <span class="mono">{{ runningCount }}</span>
        </button>
        <span class="grow" />
        <button class="btn" type="button" @click="importBats"><Icon name="import" />导入 bat</button>
        <button class="btn primary" type="button" title="Ctrl+N" @click="newProfile"><Icon name="plus" />新建环境</button>
      </header>

      <div v-if="alerts.length || orphans.length" class="alerts">
        <div v-for="a in alerts" :key="a.key" :class="['alert', a.level]" role="status">
          <Icon name="alert" />
          <p>{{ a.text }}</p>
          <div v-if="a.actions?.length" class="alert-actions">
            <button v-for="act in a.actions" :key="act.label" class="btn sm" type="button" @click="act.run">
              {{ act.label }}
            </button>
          </div>
        </div>
        <div v-if="orphans.length" class="alert info">
          <Icon name="folder" />
          <div class="orphans">
            <div class="orphans-head">
              <p>环境根目录里有 {{ orphans.length }} 个没登记的数据目录，登记后就能在这里启动：</p>
              <button
                v-if="orphans.length > 2"
                class="btn ghost sm"
                type="button"
                @click="orphansExpanded = !showOrphansList"
              >
                {{ showOrphansList ? "收起" : `展开（${orphans.length}）` }}
              </button>
            </div>
            <ul v-if="showOrphansList">
              <li v-for="o in orphans" :key="o.path">
                <span class="mono" :title="o.path">{{ o.name }}</span>
                <button class="btn sm" type="button" @click="adopt(o)">登记</button>
              </li>
            </ul>
          </div>
        </div>
      </div>

      <section class="list" aria-label="环境列表">
        <ProfileTable
          v-if="visible.length"
          :profiles="visible"
          :statuses="rt?.statuses ?? {}"
          :busy="busy"
          :sort-key="sortKey"
          :sort-dir="sortDir"
          @launch="launch"
          @close="closeProfile"
          @edit="(p) => (editing = p)"
          @action="rowAction"
          @sort="setSort"
        />
        <div v-else-if="snap && !profiles.length" class="empty">
          <h2>还没有环境</h2>
          <p>新建一个，或者把原来的 .bat 启动脚本导入进来：种子、时区、语言、代理会原样带过来。</p>
          <div class="row-inline">
            <button class="btn" type="button" @click="importBats"><Icon name="import" />导入 bat</button>
            <button class="btn primary" type="button" @click="newProfile"><Icon name="plus" />新建环境</button>
          </div>
        </div>
        <div v-else-if="snap" class="empty">
          <h2>没有符合条件的环境</h2>
          <p v-if="onlyRunning && !runningCount">当前没有正在运行的环境。</p>
          <p v-else-if="query">没有匹配“{{ query }}”的环境（已搜索名称、分组、备注、种子、地区和代理）。</p>
          <div class="row-inline">
            <button v-if="onlyRunning" class="btn" type="button" @click="onlyRunning = false">显示全部状态</button>
            <button v-if="query" class="btn" type="button" @click="query = ''">清除搜索</button>
            <button v-if="group !== null" class="btn" type="button" @click="group = null">看全部分组</button>
          </div>
        </div>
      </section>
    </main>

    <Transition name="drawer">
      <ProfileEditor
        v-if="editing && snap"
        :key="editing.id || 'new'"
        :initial="editing"
        :status="rt?.statuses[editing.id]"
        :groups="groups"
        :settings="snap.settings"
        @close="editing = null"
        @saved="onSaved"
        @deleted="onDeleted"
      />
    </Transition>
    <Transition name="drawer">
      <SettingsDrawer
        v-if="settingsOpen && snap"
        :initial="snap.settings"
        :runtime="rt"
        :config-path="snap.configPath"
        :app-version="snap.appVersion"
        @close="settingsOpen = false"
        @saved="onSettingsSaved"
        @exported="onBackupExported"
        @imported="onBackupImported"
      />
    </Transition>

    <div v-if="forceKillTarget" class="confirm-scrim" @mousedown.self="forceKillTarget = null">
      <div class="confirm-box" role="alertdialog" aria-modal="true" aria-labelledby="fk-title">
        <h2 id="fk-title">强制结束「{{ forceKillTarget.name }}」？</h2>
        <p class="confirm-desc">
          将直接终止占用该数据目录的浏览器进程。浏览器不会保存未提交的表单或标签页会话，仅建议在普通关闭无效或后台卡死时使用。
        </p>
        <div class="confirm-actions">
          <button class="btn" type="button" :disabled="forceKilling" @click="forceKillTarget = null">取消</button>
          <button class="btn danger solid" type="button" :disabled="forceKilling" @click="confirmForceKill">
            {{ forceKilling ? "正在结束…" : "强制结束进程" }}
          </button>
        </div>
      </div>
    </div>

    <div class="toasts" aria-live="polite">
      <div v-for="t in toasts" :key="t.id" :class="['toast', t.kind]" :role="t.kind === 'error' ? 'alert' : 'status'">
        <p>{{ t.text }}</p>
        <button class="btn ghost sm icon-only" type="button" aria-label="关闭提示" @click="dismiss(t.id)"><Icon name="x" :size="14" /></button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.shell {
  display: grid;
  grid-template-columns: 212px 1fr;
  height: 100%;
}

/* ---------- 柜体 ---------- */

.rail {
  --icon-knob: var(--cab);
  display: flex;
  flex-direction: column;
  min-height: 0;
  padding: 14px 12px 12px;
  background: var(--cab);
  color: var(--cab-ink);
  overflow: hidden;
  scrollbar-color: var(--cab-line) transparent;
}

.brand {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 4px;
  font-size: 15px;
  font-weight: 600;
  letter-spacing: 0.02em;
}

.mark {
  width: 22px;
  height: 22px;
  color: var(--plate);
}

.status-block {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin: 14px 0 6px;
  padding: 6px 0;
  border-top: 1px solid var(--cab-line);
  border-bottom: 1px solid var(--cab-line);
}

.status-line {
  display: grid;
  grid-template-columns: 8px auto 1fr;
  align-items: center;
  gap: 8px;
  height: 28px;
  padding: 0 6px;
  border: 0;
  border-radius: 3px;
  background: none;
  color: var(--cab-ink);
  text-align: left;
  cursor: pointer;
}

.status-line:hover {
  background: var(--cab-deep);
}

.status-label {
  color: var(--cab-ink-2);
}

.status-value {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: right;
}

.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #8fd1a5;
}

.dot.warn {
  background: #f0c35e;
}

.dot.error {
  background: #ff9a8c;
}

.rail-heading {
  margin: 14px 4px 6px;
  font-size: 12px;
  font-weight: 500;
  color: var(--cab-ink-2);
}

.plates {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  overflow-y: auto;
  padding-right: 2px;
}

.plate {
  display: flex;
  flex: none;
  justify-content: space-between;
  gap: 8px;
  height: 30px;
  align-items: center;
  padding: 0 10px;
  border: 1px solid rgba(184, 153, 90, 0.6);
  border-radius: 3px;
  background: transparent;
  color: var(--cab-ink);
  text-align: left;
  cursor: pointer;
  transition: background-color var(--step), color var(--step);
}

.plate:hover {
  background: var(--cab-deep);
}

.plate.on {
  background: var(--plate);
  color: var(--plate-ink);
  border-color: var(--plate-frame);
  box-shadow: inset 0 0 0 2px #dccb98;
  font-weight: 600;
}

.plate-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rail-foot {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-top: 8px;
}

.rail-link {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 30px;
  padding: 0 8px;
  border: 0;
  border-radius: 3px;
  background: none;
  color: var(--cab-ink);
  text-align: left;
  cursor: pointer;
}

.rail-link:hover {
  background: var(--cab-deep);
  --icon-knob: var(--cab-deep);
}

.rail-link.settings {
  margin-top: 6px;
  border-top: 1px solid var(--cab-line);
  border-radius: 0 0 3px 3px;
  padding-top: 2px;
  height: 36px;
}

.rail-ver {
  align-self: flex-start;
  margin-top: 2px;
  padding: 2px 8px;
  border: 0;
  border-radius: 3px;
  background: none;
  color: var(--cab-ink-2);
  font-size: 11px;
  opacity: 0.8;
  cursor: pointer;
}

.rail-ver:hover {
  opacity: 1;
  background: var(--cab-deep);
}

/* ---------- 主区 ---------- */

.main {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.topbar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 14px 20px 12px;
}

.topbar h1 {
  display: flex;
  flex: none;
  align-items: baseline;
  gap: 8px;
  font-size: 18px;
  font-weight: 600;
  white-space: nowrap;
}

.topbar > .btn {
  flex: none;
}

.count {
  color: var(--ink-3);
  font-size: 13px;
  font-weight: 400;
}

.search {
  position: relative;
  display: flex;
  flex: 0 1 320px;
  align-items: center;
  min-width: 170px;
  margin-left: 8px;
  color: var(--ink-3);
}

.search > .icon {
  position: absolute;
  left: 9px;
  pointer-events: none;
}

.search .input {
  padding-left: 30px;
}

.search .input.has-clear {
  padding-right: 28px;
}

.search-clear {
  position: absolute;
  right: 3px;
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 3px;
  background: transparent;
  color: var(--ink-3);
  cursor: pointer;
}

.search-clear:hover {
  background: var(--sunk);
  color: var(--ink);
}

.running-filter {
  height: 30px;
  color: var(--ink-2);
}

.running-filter.on {
  border-color: var(--stamp);
  background: var(--stamp-soft);
  color: var(--stamp);
  font-weight: 600;
}

.running-filter.on:hover:not(:disabled) {
  background: #e2e0f4;
  border-color: var(--stamp);
}

.grow {
  flex: 1;
}

.alerts {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 0 20px 10px;
}

.alert {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 8px 10px;
  border: 1px solid;
  border-radius: 4px;
}

.alert > .icon {
  flex: none;
  margin-top: 2px;
}

.alert p {
  flex: 1;
  min-width: 0;
  padding-top: 1px;
  overflow-wrap: anywhere;
}

.alert-actions {
  display: flex;
  flex: none;
  gap: 6px;
}

.alert.error {
  background: var(--danger-soft);
  border-color: #e3aba3;
  color: #6e1f17;
}

.alert.error > .icon {
  color: var(--danger);
}

.alert.warn {
  background: var(--warn-soft);
  border-color: var(--warn-line);
  color: #523600;
}

.alert.info {
  background: var(--card);
  border-color: var(--rule-strong);
}

.alert.info > .icon {
  color: var(--stamp);
}

.orphans {
  flex: 1;
  min-width: 0;
}

.orphans-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.orphans ul {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 14px;
  margin: 6px 0 0;
  padding: 0;
  list-style: none;
}

.orphans li {
  display: flex;
  align-items: center;
  gap: 6px;
}

.list {
  container: list / inline-size;
  flex: 1;
  min-height: 0;
  margin: 0 20px 20px;
  overflow: auto;
  border: 1px solid var(--rule-strong);
  border-radius: 4px;
  background: var(--card);
  box-shadow: 0 1px 3px rgba(20, 32, 26, 0.08);
}

.empty {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
  max-width: 560px;
  padding: 48px 32px;
}

.empty h2 {
  font-size: 16px;
  font-weight: 600;
}

.empty p {
  color: var(--ink-2);
}

.empty .row-inline {
  margin-top: 6px;
}

/* ---------- 提示 ---------- */

.toasts {
  position: fixed;
  right: 20px;
  bottom: 20px;
  z-index: 30;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 8px;
  max-width: min(460px, 70vw);
}

.toast {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 8px 6px 8px 12px;
  border: 1px solid var(--rule-strong);
  border-top: 2px solid var(--stamp);
  border-radius: 4px;
  background: var(--card);
  box-shadow: 0 6px 18px rgba(20, 32, 26, 0.18);
  animation: toast-in var(--step);
}

.toast.error {
  border-color: #e3aba3;
  border-top-color: var(--danger);
  background: #fffafa;
}

.toast p {
  padding-top: 3px;
  overflow-wrap: anywhere;
}

.confirm-scrim {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  padding: 20px;
  background: rgba(28, 40, 33, 0.36);
}

.confirm-box {
  width: min(440px, 92vw);
  padding: 18px 20px;
  border: 1px solid var(--rule-strong);
  border-top: 2px solid var(--danger);
  border-radius: 4px;
  background: var(--card);
  box-shadow: 0 12px 32px rgba(20, 32, 26, 0.24);
}

.confirm-box h2 {
  font-size: 15px;
  font-weight: 600;
}

.confirm-desc {
  margin-top: 8px;
  color: var(--ink-2);
}

.confirm-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 16px;
}

@keyframes toast-in {
  from {
    transform: translateY(8px);
    opacity: 0;
  }
}
</style>
