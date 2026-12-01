<script setup lang="ts">
import { open } from "@tauri-apps/plugin-dialog";
import { computed, onBeforeUnmount, reactive, ref, watch } from "vue";
import { api, errText, SEED_MAX, validHardwareConcurrency, validSeed } from "../api";
import type { Profile, ProfileStatus, Settings } from "../types";
import Drawer from "./Drawer.vue";
import Icon from "./Icon.vue";
import LaunchFields from "./LaunchFields.vue";

const props = defineProps<{
  initial: Profile;
  status?: ProfileStatus;
  groups: string[];
  settings: Settings;
}>();
const emit = defineEmits<{ close: []; saved: [Profile]; deleted: [] }>();

const isNew = props.initial.id === "";
const draft = reactive<Profile>(JSON.parse(JSON.stringify(props.initial)));
const baseline = JSON.stringify(props.initial);
const dirty = computed(() => JSON.stringify(draft) !== baseline);

const saving = ref(false);
const error = ref("");
const confirmDiscard = ref(false);
const preview = ref("");
const previewOpen = ref(false);
const copied = ref(false);
let copyTimer: number | undefined;

const autoDir = (seed: number) => `${props.settings.profilesRoot.replace(/[\\/]+$/, "")}\\profile-${seed}`;
let lastAutoDir = autoDir(props.initial.seed);

// 新环境的数据目录还是自动生成的样子时，即使中间清空过种子再重填，也能继续跟着种子改名。
watch(
  () => draft.seed,
  (seed) => {
    if (!isNew || !validSeed(seed)) return;
    if (draft.userDataDir === lastAutoDir) {
      const next = autoDir(seed);
      draft.userDataDir = next;
      lastAutoDir = next;
    }
  },
);

let previewTimer: number | undefined;
let previewSeq = 0;
watch(
  draft,
  () => {
    if (confirmDiscard.value) confirmDiscard.value = false;
    if (error.value) error.value = "";
    window.clearTimeout(previewTimer);
    const seq = ++previewSeq;
    previewTimer = window.setTimeout(async () => {
      if (!validSeed(draft.seed) || !validHardwareConcurrency(draft.hardwareConcurrency)) {
        preview.value = "";
        return;
      }
      try {
        const text = await api.previewCommand(JSON.parse(JSON.stringify(draft)));
        if (seq === previewSeq) preview.value = text;
      } catch (e) {
        if (seq === previewSeq) preview.value = errText(e);
      }
    }, 150);
  },
  { deep: true, immediate: true },
);

onBeforeUnmount(() => {
  window.clearTimeout(previewTimer);
  window.clearTimeout(copyTimer);
});

const seedChanged = computed(() => !isNew && draft.seed !== props.initial.seed);
const dirChanged = computed(() => !isNew && draft.userDataDir.trim() !== props.initial.userDataDir.trim());
const running = computed(() => props.status && props.status.state !== "stopped");

async function rollSeed() {
  try {
    draft.seed = await api.randomSeed();
  } catch (e) {
    error.value = errText(e);
  }
}

async function pickDir() {
  const dir = await open({ directory: true, defaultPath: draft.userDataDir || props.settings.profilesRoot });
  if (typeof dir === "string") draft.userDataDir = dir;
}

async function pickKernel() {
  const file = await open({
    filters: [{ name: "程序", extensions: ["exe"] }],
    defaultPath: draft.kernelPath || props.settings.kernelPath || undefined,
  });
  if (typeof file === "string") draft.kernelPath = file;
}

function localCheck(): string {
  if (!draft.name.trim()) return "名称不能为空";
  if (!validSeed(draft.seed)) return `指纹种子要是 1 到 ${SEED_MAX} 之间的整数`;
  if (!validHardwareConcurrency(draft.hardwareConcurrency)) return "CPU 核数要在 1 到 128 之间，或留空";
  if (draft.startUrls.some((u) => u.trim().startsWith("-"))) {
    return "启动网址不能以 - 开头；浏览器参数请填到「额外启动参数」";
  }
  return "";
}

async function save() {
  if (saving.value || (!isNew && !dirty.value)) return;
  error.value = localCheck();
  if (error.value) return;
  saving.value = true;
  try {
    emit("saved", await api.saveProfile(JSON.parse(JSON.stringify(draft))));
  } catch (e) {
    error.value = errText(e);
  } finally {
    saving.value = false;
  }
}

function requestClose() {
  if (dirty.value && !confirmDiscard.value) {
    confirmDiscard.value = true;
    return;
  }
  emit("close");
}

async function copyPreview() {
  if (!preview.value) return;
  try {
    await navigator.clipboard.writeText(preview.value);
    copied.value = true;
    window.clearTimeout(copyTimer);
    copyTimer = window.setTimeout(() => (copied.value = false), 1800);
  } catch (e) {
    error.value = errText(e);
  }
}

// ---------- 删除 ----------
const deleteStep = ref(false);
const deleteData = ref(false);
const deleting = ref(false);

async function confirmDelete() {
  deleting.value = true;
  try {
    await api.deleteProfile(draft.id, deleteData.value);
    emit("deleted");
  } catch (e) {
    error.value = errText(e);
    deleteStep.value = false;
  } finally {
    deleting.value = false;
  }
}
</script>

<template>
  <Drawer
    :title="isNew ? '新建环境' : `编辑「${initial.name}」`"
    :subtitle="isNew ? '保存后才会出现在列表里' : initial.userDataDir"
    @close="requestClose"
    @save="save"
  >
    <form id="profile-form" @submit.prevent="save">
      <section class="section">
        <h3>基本</h3>
        <div class="fields">
          <div class="field">
            <label for="ed-name">名称</label>
            <input id="ed-name" v-model="draft.name" class="input" maxlength="80" :aria-invalid="!draft.name.trim()" />
            <p v-if="!draft.name.trim()" class="hint error">名称不能为空</p>
          </div>
          <div class="field">
            <label for="ed-group">分组</label>
            <input id="ed-group" v-model.trim="draft.group" class="input" list="ed-groups" placeholder="留空为未分组" />
            <datalist id="ed-groups">
              <option v-for="g in groups" :key="g" :value="g" />
            </datalist>
          </div>
          <div class="field wide">
            <label for="ed-notes">备注</label>
            <textarea id="ed-notes" v-model="draft.notes" class="textarea" rows="2" placeholder="店铺、账号、用途" />
          </div>
        </div>
      </section>

      <LaunchFields :cfg="draft" id-prefix="ed">
        <template #fingerprint-lead>
          <div class="field wide">
            <label for="ed-seed">指纹种子 <span class="flag">--fingerprint</span></label>
            <div class="row-inline">
              <input
                id="ed-seed"
                v-model.number="draft.seed"
                class="input mono seed"
                type="number"
                min="1"
                :max="SEED_MAX"
                :aria-invalid="!validSeed(draft.seed)"
              />
              <button class="btn" type="button" @click="rollSeed">
                <Icon name="dice" />
                换一个
              </button>
            </div>
            <p v-if="!validSeed(draft.seed)" class="hint error">指纹种子要是 1 到 {{ SEED_MAX }} 之间的整数</p>
            <p v-else-if="seedChanged" class="hint warn">改种子会换掉这个环境的整套指纹，网站会把它当成另一台设备。</p>
            <p v-else class="hint">同一个种子每次启动指纹都一样；不同环境不能共用种子。</p>
          </div>
        </template>
      </LaunchFields>

      <section class="section">
        <h3>高级</h3>
        <div class="fields">
          <div class="field wide">
            <label for="ed-dir">数据目录 <span class="flag">--user-data-dir</span></label>
            <div class="row-inline">
              <input id="ed-dir" v-model="draft.userDataDir" class="input mono" spellcheck="false" />
              <button class="btn" type="button" @click="pickDir">
                <Icon name="folder" />
                选择
              </button>
            </div>
            <p v-if="dirChanged" class="hint warn">换目录等于换一套 Cookie 和登录状态，原目录里的数据不会搬过去。</p>
          </div>
          <div class="field wide">
            <label for="ed-kernel">单独指定内核</label>
            <div class="row-inline">
              <input
                id="ed-kernel"
                v-model.trim="draft.kernelPath"
                class="input mono"
                spellcheck="false"
                :placeholder="`留空使用设置里的内核：${settings.kernelPath || '未设置'}`"
              />
              <button class="btn" type="button" @click="pickKernel">
                <Icon name="file" />
                选择
              </button>
            </div>
            <p class="hint">一般留空。只有某个环境要用别的内核版本时才填。</p>
          </div>
        </div>
      </section>

      <section v-if="!isNew" class="section delete-zone">
        <h3>删除</h3>
        <p class="hint">从列表里删掉这个环境。数据目录默认保留，以后可以从“未登记目录”重新登记回来。</p>
        <p v-if="running" class="hint warn">环境正在运行，先关闭它再删除。</p>
        <template v-else-if="!deleteStep">
          <button class="btn danger" type="button" @click="deleteStep = true">
            <Icon name="trash" />
            删除这个环境
          </button>
        </template>
        <div v-else class="delete-confirm" role="group" aria-label="确认删除">
          <label class="check">
            <input v-model="deleteData" type="checkbox" />
            同时把数据目录移到回收站
          </label>
          <p v-if="deleteData" class="hint error">注意：将删除列表记录，并把数据目录移入回收站。</p>
          <div class="row-inline">
            <button class="btn danger solid" type="button" :disabled="deleting" @click="confirmDelete">
              {{ deleting ? "正在删除…" : deleteData ? "确认删除并移除数据" : `确认删除「${initial.name}」` }}
            </button>
            <button class="btn" type="button" @click="deleteStep = false">不删了</button>
          </div>
        </div>
      </section>
    </form>

    <template #footer>
      <div class="preview">
        <div class="preview-head">
          <button
            class="preview-toggle"
            type="button"
            :aria-expanded="previewOpen"
            @click="previewOpen = !previewOpen"
          >
            <span class="preview-label">命令行预览</span>
            <span v-if="!previewOpen && preview" class="preview-snippet mono">{{ preview }}</span>
            <span class="preview-caret">{{ previewOpen ? "收起" : "展开" }}</span>
          </button>
          <button class="btn ghost sm" type="button" :disabled="!preview" @click="copyPreview">
            <Icon :name="copied ? 'check' : 'copy'" :size="14" />
            {{ copied ? "已复制" : "复制" }}
          </button>
        </div>
        <pre v-if="previewOpen" class="mono">{{ preview || "种子填对后显示" }}</pre>
      </div>
      <p v-if="error" class="hint error foot-error" role="alert">{{ error }}</p>
      <div class="foot-actions">
        <template v-if="confirmDiscard">
          <span class="discard-text">有未保存的修改。</span>
          <button class="btn danger" type="button" @click="emit('close')">放弃修改</button>
          <button class="btn" type="button" @click="confirmDiscard = false">继续编辑</button>
        </template>
        <template v-else>
          <button class="btn" type="button" @click="requestClose">取消</button>
          <button class="btn primary" type="submit" form="profile-form" :disabled="saving || (!isNew && !dirty)">
            {{ saving ? "正在保存…" : isNew ? "创建环境" : "保存" }}
          </button>
        </template>
      </div>
    </template>
  </Drawer>
</template>

<style scoped>
.seed {
  max-width: 180px;
}

.delete-zone {
  margin-top: 36px;
  padding-top: 16px;
  border-top: 1px solid var(--rule);
}

.delete-zone .btn {
  margin-top: 10px;
}

.delete-confirm {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-top: 10px;
}

.preview-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.preview-toggle {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: 1;
  min-width: 0;
  padding: 2px 4px;
  margin-left: -4px;
  border: 0;
  border-radius: 3px;
  background: none;
  color: var(--ink-2);
  text-align: left;
  cursor: pointer;
}

.preview-toggle:hover {
  background: rgba(28, 36, 32, 0.05);
  color: var(--ink);
}

.preview-label {
  flex: none;
  font-weight: 500;
}

.preview-snippet {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--ink-3);
}

.preview-caret {
  flex: none;
  font-size: 12px;
  color: var(--stamp);
}

.preview pre {
  max-height: 76px;
  margin: 4px 0 0;
  padding: 6px 8px;
  overflow: auto;
  border: 1px solid var(--rule);
  border-radius: 4px;
  background: var(--card);
  color: var(--ink-2);
  white-space: pre-wrap;
  word-break: break-all;
  user-select: text;
}

.foot-error {
  margin-top: 8px;
}

.foot-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 10px;
}

.discard-text {
  margin-right: auto;
  color: var(--warn);
  font-weight: 500;
}
</style>
