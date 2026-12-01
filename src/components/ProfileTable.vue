<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "../i18n";
import type { Profile, ProfileStatus, RowAction, SortKey } from "../types";
import Icon from "./Icon.vue";

const { t } = useI18n();

const props = defineProps<{
  profiles: Profile[];
  statuses: Record<string, ProfileStatus>;
  busy: Record<string, "launch" | "close">;
  sortKey: SortKey;
  sortDir: 1 | -1;
}>();
const emit = defineEmits<{
  launch: [Profile];
  close: [Profile];
  edit: [Profile];
  action: [RowAction, Profile];
  sort: [SortKey];
}>();

const status = (p: Profile): ProfileStatus => props.statuses[p.id] ?? { state: "stopped" };
const pidOf = (p: Profile) => {
  const s = status(p);
  return s.state === "stopped" ? null : s.pid;
};
const exeOf = (p: Profile) => {
  const s = status(p);
  return s.state === "foreign" ? s.exe : "";
};

const pad = (n: number) => String(n).padStart(2, "0");
function stampDate(ms: number): string {
  const d = new Date(ms);
  const now = new Date();
  const hm = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(now) - day(d)) / 86400000);
  if (diff === 0) return t("table.today", { hm });
  if (diff === 1) return t("table.yesterday", { hm });
  if (d.getFullYear() === now.getFullYear()) return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${hm}`;
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

function regionText(p: Profile): string {
  return [p.platform, p.lang].filter(Boolean).join(" · ");
}

const ariaSort = (k: SortKey) =>
  props.sortKey === k ? (props.sortDir === 1 ? "ascending" : "descending") : "none";

// ---------- “更多”菜单 ----------
const menuFor = ref<string | null>(null);
const menuEl = ref<HTMLElement>();
const menuPos = ref<Record<string, string>>({});
const menuProfile = computed(() => (menuFor.value ? props.profiles.find((p) => p.id === menuFor.value) ?? null : null));

const MENU_H = 170;

watch(menuProfile, (p) => {
  if (!p && menuFor.value !== null) closeMenu();
});

async function toggleMenu(id: string) {
  if (menuFor.value === id) {
    closeMenu();
    return;
  }
  const btn = document.getElementById(`more-${id}`);
  const r = btn?.getBoundingClientRect();
  if (r) {
    const openUp = window.innerHeight - r.bottom < MENU_H + 8 && r.top > window.innerHeight - r.bottom;
    menuPos.value = {
      right: `${Math.max(8, window.innerWidth - r.right)}px`,
      ...(openUp ? { bottom: `${window.innerHeight - r.top + 4}px` } : { top: `${r.bottom + 4}px` }),
    };
  }
  menuFor.value = id;
  await nextTick();
  menuEl.value?.querySelector<HTMLElement>("[role=menuitem]")?.focus({ preventScroll: true });
  document.addEventListener("mousedown", onOutside);
  window.addEventListener("scroll", onViewportChange, true);
  window.addEventListener("resize", onViewportChange);
}

function closeMenu(refocus = false) {
  const id = menuFor.value;
  menuFor.value = null;
  document.removeEventListener("mousedown", onOutside);
  window.removeEventListener("scroll", onViewportChange, true);
  window.removeEventListener("resize", onViewportChange);
  if (refocus && id) document.getElementById(`more-${id}`)?.focus();
}

function onViewportChange() {
  closeMenu();
}

function onOutside(e: MouseEvent) {
  const target = e.target as Node | null;
  const trigger = menuFor.value ? document.getElementById(`more-${menuFor.value}`) : null;
  if (!menuEl.value?.contains(target) && !trigger?.contains(target)) closeMenu();
}

function onMenuKey(e: KeyboardEvent) {
  const items = [...(menuEl.value?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];
  const i = items.indexOf(document.activeElement as HTMLElement);
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    closeMenu(true);
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    items[(i + 1) % items.length]?.focus();
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    items[(i - 1 + items.length) % items.length]?.focus();
  } else if (e.key === "Tab") {
    closeMenu();
  }
}

function onMenuFocusOut(e: FocusEvent) {
  const next = e.relatedTarget as Node | null;
  const trigger = menuFor.value ? document.getElementById(`more-${menuFor.value}`) : null;
  if (next && !menuEl.value?.contains(next) && !trigger?.contains(next)) closeMenu();
}

function pick(action: RowAction, p: Profile) {
  closeMenu(true);
  emit("action", action, p);
}

onBeforeUnmount(() => closeMenu());
</script>

<template>
  <table class="cards">
    <thead>
      <tr>
        <th class="col-status" scope="col" :aria-sort="ariaSort('state')">
          <button type="button" class="sort" @click="emit('sort', 'state')">
            {{ t("table.status") }}<span class="sort-mark" :data-dir="sortKey === 'state' ? sortDir : 0" aria-hidden="true" />
          </button>
        </th>
        <th class="col-name" scope="col" :aria-sort="ariaSort('name')">
          <button type="button" class="sort" @click="emit('sort', 'name')">
            {{ t("table.profile") }}<span class="sort-mark" :data-dir="sortKey === 'name' ? sortDir : 0" aria-hidden="true" />
          </button>
        </th>
        <th class="col-seed" scope="col" :aria-sort="ariaSort('seed')">
          <button type="button" class="sort" @click="emit('sort', 'seed')">
            {{ t("table.seed") }}<span class="sort-mark" :data-dir="sortKey === 'seed' ? sortDir : 0" aria-hidden="true" />
          </button>
        </th>
        <th class="col-region" scope="col">{{ t("table.region") }}</th>
        <th class="col-proxy" scope="col">{{ t("table.proxy") }}</th>
        <th class="col-last" scope="col" :aria-sort="ariaSort('lastLaunchedAt')">
          <button type="button" class="sort" @click="emit('sort', 'lastLaunchedAt')">
            {{ t("table.lastLaunched") }}<span class="sort-mark" :data-dir="sortKey === 'lastLaunchedAt' ? sortDir : 0" aria-hidden="true" />
          </button>
        </th>
        <th class="col-actions" scope="col"><span class="sr-only">{{ t("table.actions") }}</span></th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="p in profiles" :key="p.id" :class="['row', status(p).state]">
        <td class="col-status">
          <template v-if="status(p).state === 'running'">
            <span class="stamp-mark">{{ t("table.running") }}</span>
          </template>
          <template v-else-if="status(p).state === 'foreign'">
            <span class="stamp-mark foreign" :title="exeOf(p)">{{ t("table.foreign") }}</span>
          </template>
          <span v-else class="idle">{{ t("table.stopped") }}</span>
        </td>
        <td class="col-name">
          <div class="name-row">
            <button type="button" class="name" :title="t('table.editTitle', { name: p.name })" @click="emit('edit', p)">{{ p.name }}</button>
            <span v-if="pidOf(p) !== null" class="pid mono">PID {{ pidOf(p) }}</span>
          </div>
          <div class="sub">
            <span v-if="p.group" class="group">{{ p.group }}</span>
            <span v-if="p.kernelPath.trim()" class="kernel-pin" :title="t('table.customKernelTitle', { path: p.kernelPath })">{{ t("table.customKernel") }}</span>
            <span v-if="p.notes" class="notes" :title="p.notes">{{ p.notes }}</span>
          </div>
          <p v-if="status(p).state === 'foreign'" class="foreign-why">
            {{ t("table.foreignWhyBefore") }}<span class="mono">{{ exeOf(p) }}</span>{{ t("table.foreignWhyAfter") }}
          </p>
        </td>
        <td class="col-seed mono">{{ p.seed }}</td>
        <td class="col-region">
          <div class="region-line">
            <span v-if="regionText(p)" class="mono">{{ regionText(p) }}</span>
            <span v-else class="muted">{{ t("table.followSystemRegion") }}</span>
          </div>
          <div class="tz region-line" :title="p.timezone || undefined">
            <span v-if="p.timezone" class="mono">{{ p.timezone }}</span>
            <span v-else class="muted">{{ t("table.followSystemTz") }}</span>
          </div>
        </td>
        <td class="col-proxy" :title="p.proxy || undefined">
          <span v-if="p.proxy" class="proxy-val mono">{{ p.proxy }}</span>
          <span v-else class="muted">{{ t("table.direct") }}</span>
        </td>
        <td class="col-last">
          <span v-if="p.lastLaunchedAt" class="date-stamp" :title="new Date(p.lastLaunchedAt).toLocaleString()">{{ stampDate(p.lastLaunchedAt) }}</span>
          <span v-else class="muted">{{ t("table.never") }}</span>
        </td>
        <td class="col-actions">
          <div class="actions">
            <template v-if="status(p).state === 'running'">
              <button class="btn stamp sm" type="button" :disabled="!!busy[p.id]" @click="emit('launch', p)">
                <Icon name="window" :size="14" />{{ t("table.focus") }}
              </button>
              <button
                class="btn sm icon-only"
                type="button"
                :disabled="!!busy[p.id]"
                :title="busy[p.id] === 'close' ? t('table.closing') : t('table.closeTitle')"
                :aria-label="t('table.closeAria', { name: p.name })"
                @click="emit('close', p)"
              >
                <Icon name="stop" :size="14" />
              </button>
            </template>
            <button v-else-if="status(p).state === 'foreign'" class="btn sm" type="button" disabled :title="t('table.foreignBlocked')">
              <Icon name="play" :size="14" />{{ t("table.launch") }}
            </button>
            <button v-else class="btn primary sm launch" type="button" :disabled="!!busy[p.id]" @click="emit('launch', p)">
              <Icon name="play" :size="14" />{{ busy[p.id] === "launch" ? t("table.launching") : t("table.launch") }}
            </button>
            <button class="btn ghost sm icon-only" type="button" :title="t('table.edit')" :aria-label="t('table.editAria', { name: p.name })" @click="emit('edit', p)">
              <Icon name="edit" :size="14" />
            </button>
            <button
              :id="`more-${p.id}`"
              class="btn ghost sm icon-only"
              type="button"
              :title="t('table.more')"
              aria-haspopup="menu"
              :aria-expanded="menuFor === p.id"
              :aria-label="t('table.moreAria', { name: p.name })"
              @click="toggleMenu(p.id)"
            >
              <Icon name="more" :size="14" />
            </button>
          </div>
        </td>
      </tr>
    </tbody>
  </table>

  <Teleport to="body">
    <div
      v-if="menuProfile"
      ref="menuEl"
      class="menu"
      :style="menuPos"
      role="menu"
      @keydown="onMenuKey"
      @focusout="onMenuFocusOut"
    >
      <button role="menuitem" type="button" @click="pick('copy', menuProfile)"><Icon name="terminal" :size="14" />{{ t("menu.copyCmd") }}</button>
      <button role="menuitem" type="button" @click="pick('clone', menuProfile)"><Icon name="copy" :size="14" />{{ t("menu.clone") }}</button>
      <button role="menuitem" type="button" @click="pick('openDir', menuProfile)"><Icon name="folder" :size="14" />{{ t("menu.openDir") }}</button>
      <button role="menuitem" type="button" @click="pick('shortcut', menuProfile)"><Icon name="shortcut" :size="14" />{{ t("menu.shortcut") }}</button>
      <template v-if="status(menuProfile).state !== 'stopped'">
        <div class="menu-sep" role="separator" />
        <button role="menuitem" class="danger-item" type="button" @click="pick('forceClose', menuProfile)">
          <Icon name="stop" :size="14" />{{ t("menu.forceClose") }}
        </button>
      </template>
    </div>
  </Teleport>
</template>

<style scoped>
.cards {
  width: 100%;
  table-layout: fixed;
  border-collapse: collapse;
}

th {
  position: sticky;
  top: 0;
  z-index: 1;
  height: 34px;
  padding: 0 10px;
  background: var(--card);
  border-bottom: 2px solid var(--redline);
  color: var(--ink-2);
  font-weight: 600;
  font-size: 12px;
  text-align: left;
  white-space: nowrap;
}

.sort {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0;
  border: 0;
  background: none;
  font-weight: inherit;
  cursor: pointer;
}

.sort:hover {
  color: var(--ink);
}

.sort-mark {
  width: 0;
  height: 0;
  border-left: 4px solid transparent;
  border-right: 4px solid transparent;
  border-top: 5px solid currentColor;
  opacity: 0;
}

.sort-mark[data-dir="1"] {
  opacity: 1;
  transform: rotate(180deg);
}

.sort-mark[data-dir="-1"] {
  opacity: 1;
}

td {
  height: 52px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--rule);
  vertical-align: middle;
}

.row {
  transition: background-color var(--step);
}

.row:hover {
  background: var(--row-hover);
}

.col-status {
  width: 72px;
  min-width: 72px;
  text-align: center;
  white-space: nowrap;
}

th.col-status .sort {
  margin-left: 8px;
}

.idle {
  font-size: 12px;
  color: var(--ink-3);
}

.col-name {
  min-width: 0;
}

.name-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}

.name {
  flex: 0 1 auto;
  min-width: 0;
  padding: 0;
  border: 0;
  background: none;
  font-size: 14px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.name:hover {
  text-decoration: underline;
  text-decoration-color: var(--rule-strong);
  text-underline-offset: 3px;
}

.sub {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  margin-top: 2px;
  font-size: 12px;
  color: var(--ink-3);
  white-space: nowrap;
  overflow: hidden;
}

.group {
  flex: none;
  padding: 0 5px;
  border: 1px solid var(--plate-frame);
  border-radius: 2px;
  background: var(--plate);
  color: var(--plate-ink);
  font-size: 11px;
  line-height: 16px;
}

.kernel-pin {
  flex: none;
  padding: 0 5px;
  border: 1px solid var(--line);
  border-radius: 2px;
  background: var(--sunk);
  color: var(--ink-2);
  font-size: 11px;
  line-height: 16px;
}

.notes {
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.pid {
  flex: none;
  color: var(--stamp);
  font-size: 11px;
}

.foreign-why {
  margin-top: 2px;
  font-size: 12px;
  color: var(--danger);
  overflow-wrap: anywhere;
}

.col-seed {
  width: 100px;
  white-space: nowrap;
}

.col-region {
  width: 164px;
  color: var(--ink-2);
  white-space: nowrap;
}

.region-line {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tz {
  color: var(--ink-3);
}

.col-proxy {
  width: 186px;
  color: var(--ink-2);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.col-last {
  width: 96px;
  white-space: nowrap;
}

.col-actions {
  width: 178px;
  white-space: nowrap;
}

.actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
}

.launch {
  min-width: 72px;
}

.menu {
  position: fixed;
  z-index: 40;
  display: flex;
  flex-direction: column;
  min-width: 176px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: 4px;
  background: var(--card);
  color: var(--ink);
  font-size: 13px;
  box-shadow: 0 6px 18px rgba(20, 32, 26, 0.16);
}

.menu button {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 30px;
  padding: 0 10px;
  border: 0;
  border-radius: 3px;
  background: none;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.menu button:hover,
.menu button:focus-visible {
  background: var(--row-hover);
  outline: none;
}

.menu-sep {
  height: 1px;
  margin: 4px 6px;
  background: var(--rule);
}

.menu button.danger-item {
  color: var(--danger);
}

.menu button.danger-item:hover,
.menu button.danger-item:focus-visible {
  background: var(--danger-soft);
}

@container list (max-width: 960px) {
  .col-last {
    display: none;
  }
}

@container list (max-width: 820px) {
  .col-proxy {
    display: none;
  }
}
</style>
