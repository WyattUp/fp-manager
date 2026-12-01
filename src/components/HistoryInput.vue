<script setup lang="ts">
import { computed, inject, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { historyKey } from "../history";
import { useI18n } from "../i18n";
import type { HistoryField } from "../types";
import Icon from "./Icon.vue";

const { t } = useI18n();

// 可以直接填的单行输入框，点开能选之前保存过的值（每条后面的 × 删掉这条历史），
// 再往下是内置的常用值。列表不按已填的内容过滤，随时能看到全部。
const props = defineProps<{
  id: string;
  modelValue: string;
  field: HistoryField;
  presets?: string[];
  placeholder?: string;
}>();
const emit = defineEmits<{ "update:modelValue": [value: string] }>();

const ctx = inject(historyKey, null);

interface Row {
  value: string;
  /** 来自保存过的历史，可以删；内置常用值不能删。 */
  removable: boolean;
}

const rows = computed<Row[]>(() => {
  const saved = ctx?.history.value[props.field] ?? [];
  const common = (props.presets ?? []).filter((p) => !saved.includes(p));
  return [
    ...saved.map((value) => ({ value, removable: true })),
    ...common.map((value) => ({ value, removable: false })),
  ];
});

const root = ref<HTMLElement>();
const inputEl = ref<HTMLInputElement>();
const listEl = ref<HTMLElement>();
const open = ref(false);
const active = ref(-1);
const listStyle = ref<Record<string, string>>({});
const listId = computed(() => `${props.id}-list`);

const ROW_H = 28;
const GROUP_H = 22;
const LIST_MAX = 240;

function scrollToActive() {
  nextTick(() => document.getElementById(`${listId.value}-${active.value}`)?.scrollIntoView({ block: "nearest" }));
}

function updatePosition() {
  if (!inputEl.value) return;
  const box = inputEl.value.getBoundingClientRect();
  const below = window.innerHeight - box.bottom;
  const above = box.top;
  const groups = new Set(rows.value.map((r) => r.removable)).size;
  const need = Math.min(LIST_MAX, rows.value.length * ROW_H + groups * GROUP_H + 8);
  const openUp = below < need && above > below;
  const maxH = Math.min(LIST_MAX, Math.max(120, (openUp ? above : below) - 8));
  listStyle.value = {
    left: `${box.left}px`,
    width: `${box.width}px`,
    maxHeight: `${maxH}px`,
    ...(openUp ? { bottom: `${window.innerHeight - box.top + 3}px` } : { top: `${box.bottom + 3}px` }),
  };
}

function onViewportChange(e?: Event) {
  if (e?.type === "scroll" && listEl.value && e.target instanceof Node && listEl.value.contains(e.target)) {
    return;
  }
  close();
}

function onOutsideMouse(e: MouseEvent) {
  const target = e.target as Node | null;
  if (!root.value?.contains(target) && !listEl.value?.contains(target)) {
    close();
  }
}

function openList() {
  if (open.value || !rows.value.length || !inputEl.value) return;
  active.value = rows.value.findIndex((r) => r.value === props.modelValue);
  updatePosition();
  open.value = true;
  window.addEventListener("scroll", onViewportChange, true);
  window.addEventListener("resize", onViewportChange);
  document.addEventListener("mousedown", onOutsideMouse);
  if (active.value >= 0) scrollToActive();
}

function close() {
  if (!open.value) return;
  open.value = false;
  active.value = -1;
  window.removeEventListener("scroll", onViewportChange, true);
  window.removeEventListener("resize", onViewportChange);
  document.removeEventListener("mousedown", onOutsideMouse);
}

watch(rows, (list) => {
  if (!list.length && open.value) close();
  else if (open.value) nextTick(updatePosition);
});

onBeforeUnmount(close);

function toggle() {
  if (open.value) {
    close();
  } else {
    inputEl.value?.focus();
    openList();
  }
}

function pick(value: string) {
  emit("update:modelValue", value);
  close();
  inputEl.value?.focus();
}

function forget(value: string) {
  ctx?.forget(props.field, value);
  active.value = -1;
}

function onInput(e: Event) {
  emit("update:modelValue", (e.target as HTMLInputElement).value);
}

function onBlur() {
  const trimmed = props.modelValue.trim();
  if (trimmed !== props.modelValue) emit("update:modelValue", trimmed);
}

function onKey(e: KeyboardEvent) {
  const n = rows.value.length;
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    if (!n) return;
    e.preventDefault();
    if (!open.value) {
      openList();
      return;
    }
    const down = e.key === "ArrowDown";
    active.value = active.value < 0 ? (down ? 0 : n - 1) : (active.value + (down ? 1 : n - 1)) % n;
    scrollToActive();
  } else if (e.key === "Enter" && open.value && active.value >= 0) {
    e.preventDefault();
    pick(rows.value[active.value].value);
  } else if (e.key === "Escape" && open.value && n > 0) {
    // 只收起列表，不让抽屉跟着关。
    e.preventDefault();
    e.stopPropagation();
    close();
  }
}

function onFocusOut(e: FocusEvent) {
  const next = e.relatedTarget as Node | null;
  if (!root.value?.contains(next) && !listEl.value?.contains(next)) close();
}
</script>

<template>
  <div ref="root" class="hi" @focusout="onFocusOut">
    <input
      :id="id"
      ref="inputEl"
      class="input mono"
      type="text"
      role="combobox"
      :value="modelValue"
      :placeholder="placeholder"
      :aria-expanded="open && rows.length > 0"
      :aria-controls="listId"
      :aria-activedescendant="active >= 0 ? `${listId}-${active}` : undefined"
      spellcheck="false"
      autocomplete="off"
      @input="onInput"
      @blur="onBlur"
      @keydown="onKey"
      @mousedown="openList"
    />
    <button
      v-if="rows.length"
      class="hi-toggle"
      :class="{ open: open && rows.length > 0 }"
      type="button"
      tabindex="-1"
      :aria-label="t('hi.toggleAria')"
      @mousedown.prevent
      @click="toggle"
    >
      <Icon name="chevron" :size="14" />
    </button>
    <Teleport to="body">
      <ul
        v-if="open && rows.length"
        :id="listId"
        ref="listEl"
        class="hi-list"
        :style="listStyle"
        role="listbox"
        @mousedown.prevent
      >
        <template v-for="(row, i) in rows" :key="`${row.removable ? 'h' : 'p'}:${row.value}`">
          <li v-if="i === 0 || rows[i - 1].removable !== row.removable" class="hi-group" role="presentation">
            {{ row.removable ? t("hi.history") : t("hi.common") }}
          </li>
          <li
            :id="`${listId}-${i}`"
            class="hi-row"
            :class="{ active: i === active, current: row.value === modelValue }"
            role="option"
            :aria-selected="row.value === modelValue"
            @mouseenter="active = i"
            @click="pick(row.value)"
          >
            <span class="hi-val" :title="row.value">{{ row.value }}</span>
            <button
              v-if="row.removable"
              class="hi-del"
              type="button"
              tabindex="-1"
              :title="t('hi.forgetTitle')"
              :aria-label="t('hi.forgetAria', { value: row.value })"
              @click.stop="forget(row.value)"
            >
              <Icon name="x" :size="12" />
            </button>
          </li>
        </template>
      </ul>
    </Teleport>
  </div>
</template>

<style scoped>
.hi {
  position: relative;
}

.hi .input {
  padding-right: 30px;
}

.hi-toggle {
  position: absolute;
  top: 1px;
  right: 1px;
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 0;
  border-radius: 3px;
  background: transparent;
  color: var(--ink-3);
  cursor: pointer;
}

.hi-toggle :deep(svg) {
  transition: transform var(--step);
}

.hi-toggle.open :deep(svg) {
  transform: rotate(180deg);
}

.hi-toggle:hover {
  background: var(--sunk);
  color: var(--ink);
}

.hi-list {
  position: fixed;
  z-index: 40;
  margin: 0;
  padding: 3px 0;
  overflow-y: auto;
  list-style: none;
  color: var(--ink);
  font-size: 13px;
  background: #fff;
  border: 1px solid var(--rule-strong);
  border-radius: 4px;
  box-shadow: 0 6px 18px rgba(20, 32, 26, 0.16);
}

.hi-group {
  height: 22px;
  padding: 4px 9px 0;
  color: var(--ink-3);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.06em;
}

.hi-row {
  display: flex;
  align-items: center;
  gap: 4px;
  height: 28px;
  padding: 0 3px 0 9px;
  font-family: var(--font-data);
  font-size: 12px;
  cursor: pointer;
}

.hi-row.current {
  background: var(--stamp-soft);
}

.hi-row.active {
  background: var(--row-hover);
}

.hi-row.current.active {
  background: #e0dff3;
}

.hi-val {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.hi-del {
  display: grid;
  flex: none;
  place-items: center;
  width: 22px;
  height: 22px;
  padding: 0;
  border: 0;
  border-radius: 3px;
  background: transparent;
  color: var(--ink-3);
  cursor: pointer;
}

.hi-del:hover {
  background: var(--danger-soft);
  color: var(--danger);
}
</style>
