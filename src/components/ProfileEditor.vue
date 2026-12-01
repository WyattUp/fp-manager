<script setup lang="ts">
import { open } from "@tauri-apps/plugin-dialog";
import { computed, onBeforeUnmount, reactive, ref, watch } from "vue";
import { api, errText, SEED_MAX, validHardwareConcurrency, validSeed } from "../api";
import { useI18n } from "../i18n";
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
const { t } = useI18n();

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
    filters: [{ name: t("editor.pickExeFilter"), extensions: ["exe"] }],
    defaultPath: draft.kernelPath || props.settings.kernelPath || undefined,
  });
  if (typeof file === "string") draft.kernelPath = file;
}

function localCheck(): string {
  if (!draft.name.trim()) return t("editor.nameRequired");
  if (!validSeed(draft.seed)) return t("editor.seedInvalid", { max: SEED_MAX });
  if (!validHardwareConcurrency(draft.hardwareConcurrency)) return t("editor.hcInvalid");
  if (draft.startUrls.some((u) => u.trim().startsWith("-"))) return t("editor.startUrlInvalid");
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
    :title="isNew ? t('editor.newTitle') : t('editor.editTitle', { name: initial.name })"
    :subtitle="isNew ? t('editor.newSubtitle') : initial.userDataDir"
    @close="requestClose"
    @save="save"
  >
    <form id="profile-form" @submit.prevent="save">
      <section class="section">
        <h3>{{ t("editor.basic") }}</h3>
        <div class="fields">
          <div class="field">
            <label for="ed-name">{{ t("editor.name") }}</label>
            <input id="ed-name" v-model="draft.name" class="input" maxlength="80" :aria-invalid="!draft.name.trim()" />
            <p v-if="!draft.name.trim()" class="hint error">{{ t("editor.nameRequired") }}</p>
          </div>
          <div class="field">
            <label for="ed-group">{{ t("editor.group") }}</label>
            <input id="ed-group" v-model.trim="draft.group" class="input" list="ed-groups" :placeholder="t('editor.groupPlaceholder')" />
            <datalist id="ed-groups">
              <option v-for="g in groups" :key="g" :value="g" />
            </datalist>
          </div>
          <div class="field wide">
            <label for="ed-notes">{{ t("editor.notes") }}</label>
            <textarea id="ed-notes" v-model="draft.notes" class="textarea" rows="2" :placeholder="t('editor.notesPlaceholder')" />
          </div>
        </div>
      </section>

      <LaunchFields :cfg="draft" id-prefix="ed">
        <template #fingerprint-lead>
          <div class="field wide">
            <label for="ed-seed">{{ t("editor.seed") }} <span class="flag">--fingerprint</span></label>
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
                {{ t("editor.rollSeed") }}
              </button>
            </div>
            <p v-if="!validSeed(draft.seed)" class="hint error">{{ t("editor.seedInvalid", { max: SEED_MAX }) }}</p>
            <p v-else-if="seedChanged" class="hint warn">{{ t("editor.seedChanged") }}</p>
            <p v-else class="hint">{{ t("editor.seedHint") }}</p>
          </div>
        </template>
      </LaunchFields>

      <section class="section">
        <h3>{{ t("editor.advanced") }}</h3>
        <div class="fields">
          <div class="field wide">
            <label for="ed-dir">{{ t("editor.dataDir") }} <span class="flag">--user-data-dir</span></label>
            <div class="row-inline">
              <input id="ed-dir" v-model="draft.userDataDir" class="input mono" spellcheck="false" />
              <button class="btn" type="button" @click="pickDir">
                <Icon name="folder" />
                {{ t("editor.pick") }}
              </button>
            </div>
            <p v-if="dirChanged" class="hint warn">{{ t("editor.dirChanged") }}</p>
          </div>
          <div class="field wide">
            <label for="ed-kernel">{{ t("editor.customKernel") }}</label>
            <div class="row-inline">
              <input
                id="ed-kernel"
                v-model.trim="draft.kernelPath"
                class="input mono"
                spellcheck="false"
                :placeholder="t('editor.customKernelPlaceholder', { path: settings.kernelPath || t('status.unset') })"
              />
              <button class="btn" type="button" @click="pickKernel">
                <Icon name="file" />
                {{ t("editor.pick") }}
              </button>
            </div>
            <p class="hint">{{ t("editor.customKernelHint") }}</p>
          </div>
        </div>
      </section>

      <section v-if="!isNew" class="section delete-zone">
        <h3>{{ t("editor.delete") }}</h3>
        <p class="hint">{{ t("editor.deleteDesc") }}</p>
        <p v-if="running" class="hint warn">{{ t("editor.deleteRunning") }}</p>
        <template v-else-if="!deleteStep">
          <button class="btn danger" type="button" @click="deleteStep = true">
            <Icon name="trash" />
            {{ t("editor.deleteBtn") }}
          </button>
        </template>
        <div v-else class="delete-confirm" role="group" :aria-label="t('editor.deleteConfirmAria')">
          <label class="check">
            <input v-model="deleteData" type="checkbox" />
            {{ t("editor.deleteDataCheck") }}
          </label>
          <p v-if="deleteData" class="hint error">{{ t("editor.deleteDataWarn") }}</p>
          <div class="row-inline">
            <button class="btn danger solid" type="button" :disabled="deleting" @click="confirmDelete">
              {{ deleting ? t("editor.deleting") : deleteData ? t("editor.confirmDeleteWithData") : t("editor.confirmDelete", { name: initial.name }) }}
            </button>
            <button class="btn" type="button" @click="deleteStep = false">{{ t("editor.cancelDelete") }}</button>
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
            <span class="preview-label">{{ t("editor.preview") }}</span>
            <span v-if="!previewOpen && preview" class="preview-snippet mono">{{ preview }}</span>
            <span class="preview-caret">{{ previewOpen ? t("editor.collapse") : t("editor.expand") }}</span>
          </button>
          <button class="btn ghost sm" type="button" :disabled="!preview" @click="copyPreview">
            <Icon :name="copied ? 'check' : 'copy'" :size="14" />
            {{ copied ? t("editor.copied") : t("editor.copy") }}
          </button>
        </div>
        <pre v-if="previewOpen" class="mono">{{ preview || t("editor.previewNeedSeed") }}</pre>
      </div>
      <p v-if="error" class="hint error foot-error" role="alert">{{ error }}</p>
      <div class="foot-actions">
        <template v-if="confirmDiscard">
          <span class="discard-text">{{ t("drawer.unsaved") }}</span>
          <button class="btn danger" type="button" @click="emit('close')">{{ t("drawer.discard") }}</button>
          <button class="btn" type="button" @click="confirmDiscard = false">{{ t("drawer.keepEditing") }}</button>
        </template>
        <template v-else>
          <button class="btn" type="button" @click="requestClose">{{ t("drawer.cancel") }}</button>
          <button class="btn primary" type="submit" form="profile-form" :disabled="saving || (!isNew && !dirty)">
            {{ saving ? t("drawer.saving") : isNew ? t("editor.createBtn") : t("drawer.save") }}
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
