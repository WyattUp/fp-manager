<script setup lang="ts">
import { open, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { computed, reactive, ref, watch } from "vue";
import { api, errText, KERNEL_RELEASES_URL, REPO_URL, validHardwareConcurrency } from "../api";
import type { ImportReport, Runtime, Settings } from "../types";
import Drawer from "./Drawer.vue";
import Icon from "./Icon.vue";
import LaunchFields from "./LaunchFields.vue";

const props = defineProps<{
  initial: Settings;
  runtime: Runtime | null;
  configPath: string;
  appVersion: string;
}>();
const emit = defineEmits<{
  close: [];
  saved: [Settings];
  exported: [number];
  imported: [ImportReport];
}>();

const draft = reactive<Settings>(JSON.parse(JSON.stringify(props.initial)));
const baseline = JSON.stringify(props.initial);
const dirty = computed(() => JSON.stringify(draft) !== baseline);
const saving = ref(false);
const backingUp = ref(false);
const error = ref("");
const confirmDiscard = ref(false);

const kernelSaved = computed(() => draft.kernelPath.trim() === props.initial.kernelPath);
const kernel = computed(() => props.runtime?.kernel);

watch(
  draft,
  () => {
    if (confirmDiscard.value) confirmDiscard.value = false;
    if (error.value) error.value = "";
  },
  { deep: true },
);

async function pickKernel() {
  const file = await open({
    filters: [{ name: "程序", extensions: ["exe"] }],
    defaultPath: draft.kernelPath || undefined,
  });
  if (typeof file === "string") draft.kernelPath = file;
}

async function pickRoot() {
  const dir = await open({ directory: true, defaultPath: draft.profilesRoot || undefined });
  if (typeof dir === "string") draft.profilesRoot = dir;
}

function localCheck(): string {
  if (!draft.profilesRoot.trim()) return "环境根目录不能为空";
  if (!validHardwareConcurrency(draft.defaults.hardwareConcurrency)) {
    return "默认 CPU 核数要在 1 到 128 之间，或留空";
  }
  if (draft.defaults.startUrls.some((u) => u.trim().startsWith("-"))) {
    return "默认启动网址不能以 - 开头；浏览器参数请填到「额外启动参数」";
  }
  return "";
}

async function save() {
  if (saving.value || !dirty.value) return;
  error.value = localCheck();
  if (error.value) return;
  saving.value = true;
  try {
    emit("saved", await api.saveSettings(JSON.parse(JSON.stringify(draft))));
  } catch (e) {
    error.value = errText(e);
  } finally {
    saving.value = false;
  }
}

async function reveal(target: "kernel" | "profilesRoot" | "config") {
  try {
    await api.openPath(target);
  } catch (e) {
    error.value = errText(e);
  }
}

async function openExternal(url: string) {
  try {
    await api.openExternal(url);
  } catch (e) {
    error.value = errText(e);
  }
}

async function exportBackup() {
  if (backingUp.value) return;
  const date = new Date().toISOString().slice(0, 10);
  const target = await saveDialog({
    title: "导出配置备份",
    defaultPath: `fp-manager-backup-${date}.json`,
    filters: [{ name: "JSON 备份", extensions: ["json"] }],
  });
  if (!target) return;
  backingUp.value = true;
  error.value = "";
  try {
    const count = await api.exportBackup(target);
    emit("exported", count);
  } catch (e) {
    error.value = errText(e);
  } finally {
    backingUp.value = false;
  }
}

async function importBackup() {
  if (backingUp.value) return;
  const picked = await open({
    multiple: false,
    title: "选择配置备份文件",
    filters: [{ name: "JSON 备份", extensions: ["json"] }],
  });
  if (typeof picked !== "string") return;
  backingUp.value = true;
  error.value = "";
  try {
    const report = await api.importBackup(picked);
    emit("imported", report);
  } catch (e) {
    error.value = errText(e);
  } finally {
    backingUp.value = false;
  }
}

function requestClose() {
  if (dirty.value && !confirmDiscard.value) {
    confirmDiscard.value = true;
    return;
  }
  emit("close");
}
</script>

<template>
  <Drawer title="设置" :subtitle="configPath" @close="requestClose" @save="save">
    <form id="settings-form" @submit.prevent="save">
      <section class="section">
        <h3>内核</h3>
        <div class="fields">
          <div class="field wide">
            <label for="st-kernel">内核程序</label>
            <div class="row-inline">
              <input
                id="st-kernel"
                v-model.trim="draft.kernelPath"
                class="input mono"
                spellcheck="false"
                placeholder="例如 C:\Tools\fingerprint-chromium\chrome.exe"
              />
              <button class="btn" type="button" @click="pickKernel"><Icon name="file" />选择</button>
            </div>
            <p class="hint">
              请选择从 fingerprint-chromium 解压目录中的 <span class="mono">chrome.exe</span>。本工具不内置浏览器内核。
            </p>
          </div>
        </div>
        <dl v-if="kernelSaved && kernel && draft.kernelPath" class="facts">
          <dt>版本</dt>
          <dd class="mono">{{ kernel.exists ? kernel.version ?? "读不到版本" : "文件不存在" }}</dd>
        </dl>
        <p v-else-if="!kernelSaved" class="hint">保存后显示版本。</p>
        <div class="row-inline actions">
          <button class="btn" type="button" :disabled="!initial.kernelPath" @click="reveal('kernel')">
            <Icon name="folder" />打开内核目录
          </button>
          <button class="btn" type="button" @click="openExternal(KERNEL_RELEASES_URL)">
            <Icon name="shortcut" />下载 fingerprint-chromium
          </button>
        </div>
      </section>

      <section class="section">
        <h3>环境数据</h3>
        <div class="fields">
          <div class="field wide">
            <label for="st-root">环境根目录</label>
            <div class="row-inline">
              <input id="st-root" v-model.trim="draft.profilesRoot" class="input mono" spellcheck="false" />
              <button class="btn" type="button" @click="pickRoot"><Icon name="folder" />选择</button>
            </div>
            <p class="hint">新环境的数据目录默认建在这里；这里没登记的数据目录会出现在列表上方。</p>
          </div>
        </div>
        <div class="row-inline actions">
          <button class="btn" type="button" :disabled="!initial.profilesRoot" @click="reveal('profilesRoot')">
            <Icon name="folder" />打开环境根目录
          </button>
        </div>
      </section>

      <section class="section">
        <h3>新环境默认值</h3>
        <p class="hint">新建环境和登记目录时预先填好这些参数；已有环境不受影响。</p>
      </section>
      <LaunchFields :cfg="draft.defaults" id-prefix="def" />

      <section class="section">
        <h3>窗口</h3>
        <label class="check">
          <input v-model="draft.closeToTray" type="checkbox" />
          关闭窗口时缩到托盘（托盘菜单里可以直接启动环境）
        </label>
      </section>

      <section class="section">
        <h3>配置备份与迁移</h3>
        <p class="hint">
          导出所有环境记录、默认启动参数与输入历史为 JSON（不含本机内核路径，便于换机恢复；导入时自动跳过种子或目录冲突项）。
        </p>
        <div class="row-inline actions">
          <button class="btn" type="button" :disabled="backingUp" @click="exportBackup">
            <Icon name="export" />导出配置 (JSON)
          </button>
          <button class="btn" type="button" :disabled="backingUp" @click="importBackup">
            <Icon name="import" />导入配置 (JSON)
          </button>
        </div>
      </section>

      <section class="section about">
        <h3>关于</h3>
        <dl class="facts">
          <dt>版本</dt>
          <dd class="mono">FP Manager v{{ appVersion }}</dd>
          <dt>开源协议</dt>
          <dd>MIT License</dd>
        </dl>
        <div class="row-inline actions">
          <button class="btn" type="button" @click="openExternal(REPO_URL)">
            <Icon name="shortcut" />GitHub 项目主页
          </button>
        </div>
      </section>
    </form>

    <template #footer>
      <p v-if="error" class="hint error" role="alert">{{ error }}</p>
      <div class="foot-actions">
        <button class="btn ghost" type="button" @click="reveal('config')"><Icon name="file" />打开配置文件</button>
        <span class="spacer" />
        <template v-if="confirmDiscard">
          <span class="discard-text">有未保存的修改。</span>
          <button class="btn danger" type="button" @click="emit('close')">放弃修改</button>
          <button class="btn" type="button" @click="confirmDiscard = false">继续编辑</button>
        </template>
        <template v-else>
          <button class="btn" type="button" @click="requestClose">取消</button>
          <button class="btn primary" type="submit" form="settings-form" :disabled="saving || !dirty">
            {{ saving ? "正在保存…" : "保存设置" }}
          </button>
        </template>
      </div>
    </template>
  </Drawer>
</template>

<style scoped>
.facts {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 4px 14px;
  margin: 10px 0 0;
  padding: 8px 10px;
  border: 1px solid var(--rule);
  border-radius: 4px;
  background: var(--sunk);
}

.facts dt {
  color: var(--ink-3);
}

.facts dd {
  margin: 0;
  min-width: 0;
  overflow-wrap: anywhere;
}

.actions {
  flex-wrap: wrap;
  margin-top: 10px;
}

.about {
  margin-top: 8px;
  border-top: 1px solid var(--rule);
}

.foot-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 4px;
}

.spacer {
  flex: 1;
}

.discard-text {
  color: var(--warn);
  font-weight: 500;
}
</style>
