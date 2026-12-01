<script setup lang="ts">
import { open, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { computed, reactive, ref, watch } from "vue";
import { api, errText, KERNEL_RELEASES_URL, REPO_URL, validHardwareConcurrency } from "../api";
import { normalizeLang, useI18n } from "../i18n";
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
const { t } = useI18n();

const normalizedInit: Settings = {
  ...JSON.parse(JSON.stringify(props.initial)),
  language: normalizeLang(props.initial.language),
};
const draft = reactive<Settings>(JSON.parse(JSON.stringify(normalizedInit)));
const baseline = JSON.stringify(normalizedInit);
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
    filters: [{ name: t("editor.pickExeFilter"), extensions: ["exe"] }],
    defaultPath: draft.kernelPath || undefined,
  });
  if (typeof file === "string") draft.kernelPath = file;
}

async function pickRoot() {
  const dir = await open({ directory: true, defaultPath: draft.profilesRoot || undefined });
  if (typeof dir === "string") draft.profilesRoot = dir;
}

function localCheck(): string {
  if (!draft.profilesRoot.trim()) return t("settings.rootRequired");
  if (!validHardwareConcurrency(draft.defaults.hardwareConcurrency)) {
    return t("settings.defaultHcInvalid");
  }
  if (draft.defaults.startUrls.some((u) => u.trim().startsWith("-"))) {
    return t("settings.defaultUrlInvalid");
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
    title: t("settings.exportDialogTitle"),
    defaultPath: `fp-manager-backup-${date}.json`,
    filters: [{ name: t("settings.jsonFilter"), extensions: ["json"] }],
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
    title: t("settings.importDialogTitle"),
    filters: [{ name: t("settings.jsonFilter"), extensions: ["json"] }],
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
  <Drawer :title="t('settings.title')" :subtitle="configPath" @close="requestClose" @save="save">
    <form id="settings-form" @submit.prevent="save">
      <section class="section">
        <h3>{{ t("settings.kernelSection") }}</h3>
        <div class="fields">
          <div class="field wide">
            <label for="st-kernel">{{ t("settings.kernelExe") }}</label>
            <div class="row-inline">
              <input
                id="st-kernel"
                v-model.trim="draft.kernelPath"
                class="input mono"
                spellcheck="false"
                :placeholder="t('settings.kernelPlaceholder')"
              />
              <button class="btn" type="button" @click="pickKernel"><Icon name="file" />{{ t("editor.pick") }}</button>
            </div>
            <p class="hint">
              {{ t("settings.kernelHintPrefix") }}<span class="mono">chrome.exe</span>{{ t("settings.kernelHintSuffix") }}
            </p>
          </div>
        </div>
        <dl v-if="kernelSaved && kernel && draft.kernelPath" class="facts">
          <dt>{{ t("settings.version") }}</dt>
          <dd class="mono">{{ kernel.exists ? kernel.version ?? t("settings.versionUnknown") : t("status.missing") }}</dd>
        </dl>
        <p v-else-if="!kernelSaved" class="hint">{{ t("settings.saveToShowVersion") }}</p>
        <div class="row-inline actions">
          <button class="btn" type="button" :disabled="!initial.kernelPath" @click="reveal('kernel')">
            <Icon name="folder" />{{ t("settings.openKernelDir") }}
          </button>
          <button class="btn" type="button" @click="openExternal(KERNEL_RELEASES_URL)">
            <Icon name="shortcut" />{{ t("settings.downloadKernel") }}
          </button>
        </div>
      </section>

      <section class="section">
        <h3>{{ t("settings.dataSection") }}</h3>
        <div class="fields">
          <div class="field wide">
            <label for="st-root">{{ t("settings.profilesRoot") }}</label>
            <div class="row-inline">
              <input id="st-root" v-model.trim="draft.profilesRoot" class="input mono" spellcheck="false" />
              <button class="btn" type="button" @click="pickRoot"><Icon name="folder" />{{ t("editor.pick") }}</button>
            </div>
            <p class="hint">{{ t("settings.profilesRootHint") }}</p>
          </div>
        </div>
        <div class="row-inline actions">
          <button class="btn" type="button" :disabled="!initial.profilesRoot" @click="reveal('profilesRoot')">
            <Icon name="folder" />{{ t("settings.openProfilesRoot") }}
          </button>
        </div>
      </section>

      <section class="section">
        <h3>{{ t("settings.defaultsSection") }}</h3>
        <p class="hint">{{ t("settings.defaultsHint") }}</p>
      </section>
      <LaunchFields :cfg="draft.defaults" id-prefix="def" />

      <section class="section">
        <h3>{{ t("settings.windowSection") }}</h3>
        <div class="fields">
          <div class="field">
            <label for="st-lang">{{ t("settings.languageLabel") }}</label>
            <select id="st-lang" v-model="draft.language" class="select">
              <option value="zh-CN">简体中文</option>
              <option value="en-US">English</option>
            </select>
          </div>
          <div class="field wide">
            <label class="check">
              <input v-model="draft.closeToTray" type="checkbox" />
              {{ t("settings.closeToTray") }}
            </label>
          </div>
        </div>
      </section>

      <section class="section">
        <h3>{{ t("settings.backupSection") }}</h3>
        <p class="hint">{{ t("settings.backupHint") }}</p>
        <div class="row-inline actions">
          <button class="btn" type="button" :disabled="backingUp" @click="exportBackup">
            <Icon name="export" />{{ t("settings.exportJson") }}
          </button>
          <button class="btn" type="button" :disabled="backingUp" @click="importBackup">
            <Icon name="import" />{{ t("settings.importJson") }}
          </button>
        </div>
      </section>

      <section class="section about">
        <h3>{{ t("settings.aboutSection") }}</h3>
        <dl class="facts">
          <dt>{{ t("settings.version") }}</dt>
          <dd class="mono">FP Manager v{{ appVersion }}</dd>
          <dt>{{ t("settings.license") }}</dt>
          <dd>MIT License</dd>
        </dl>
        <div class="row-inline actions">
          <button class="btn" type="button" @click="openExternal(REPO_URL)">
            <Icon name="shortcut" />{{ t("settings.githubRepo") }}
          </button>
        </div>
      </section>
    </form>

    <template #footer>
      <p v-if="error" class="hint error" role="alert">{{ error }}</p>
      <div class="foot-actions">
        <button class="btn ghost" type="button" @click="reveal('config')"><Icon name="file" />{{ t("alert.openConfig") }}</button>
        <span class="spacer" />
        <template v-if="confirmDiscard">
          <span class="discard-text">{{ t("drawer.unsaved") }}</span>
          <button class="btn danger" type="button" @click="emit('close')">{{ t("drawer.discard") }}</button>
          <button class="btn" type="button" @click="confirmDiscard = false">{{ t("drawer.keepEditing") }}</button>
        </template>
        <template v-else>
          <button class="btn" type="button" @click="requestClose">{{ t("drawer.cancel") }}</button>
          <button class="btn primary" type="submit" form="settings-form" :disabled="saving || !dirty">
            {{ saving ? t("drawer.saving") : t("settings.saveBtn") }}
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
