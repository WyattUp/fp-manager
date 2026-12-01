<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "../i18n";
import Icon from "./Icon.vue";

defineProps<{ title: string; subtitle?: string }>();
const emit = defineEmits<{ close: []; save: [] }>();
const { t } = useI18n();

const panel = ref<HTMLElement>();
let previous: HTMLElement | null = null;

const FOCUSABLE = "input:not([disabled]),select:not([disabled]),textarea:not([disabled]),button:not([disabled]),[href]";

function onKey(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "s") {
    e.preventDefault();
    emit("save");
    return;
  }
  if (e.key === "Escape") {
    e.preventDefault();
    emit("close");
    return;
  }
  // 抽屉打开时 Tab 只在抽屉里循环。
  if (e.key === "Tab" && panel.value) {
    const items = [...panel.value.querySelectorAll<HTMLElement>(FOCUSABLE)];
    if (!items.length) return;
    const first = items[0];
    const last = items[items.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }
}

onMounted(() => {
  previous = document.activeElement as HTMLElement | null;
  panel.value?.querySelector<HTMLElement>(".drawer-body " + FOCUSABLE.split(",").join(",.drawer-body "))?.focus();
  document.addEventListener("keydown", onKey);
});

onBeforeUnmount(() => {
  document.removeEventListener("keydown", onKey);
  previous?.focus?.();
});
</script>

<template>
  <div class="scrim" @mousedown.self="emit('close')">
    <aside ref="panel" class="drawer" role="dialog" aria-modal="true" :aria-label="title">
      <header class="drawer-head">
        <div class="drawer-title">
          <h2>{{ title }}</h2>
          <p v-if="subtitle" class="mono muted" :title="subtitle">{{ subtitle }}</p>
        </div>
        <button class="btn ghost icon-only" type="button" :title="t('drawer.closeTitle')" :aria-label="t('drawer.closeAria')" @click="emit('close')">
          <Icon name="x" />
        </button>
      </header>
      <div class="drawer-body">
        <slot />
      </div>
      <footer class="drawer-foot">
        <slot name="footer" />
      </footer>
    </aside>
  </div>
</template>

<style scoped>
.scrim {
  position: fixed;
  inset: 0;
  z-index: 20;
  display: flex;
  justify-content: flex-end;
  background: rgba(28, 40, 33, 0.28);
}

.drawer {
  display: flex;
  flex-direction: column;
  width: min(600px, 94vw);
  height: 100%;
  background: var(--card);
  border-left: 1px solid var(--rule-strong);
  box-shadow: -10px 0 28px rgba(20, 32, 26, 0.2);
}

.drawer-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 20px 12px;
  border-bottom: 2px solid var(--redline);
}

.drawer-title {
  min-width: 0;
}

.drawer-title h2 {
  font-size: 16px;
  font-weight: 600;
}

.drawer-title p {
  margin-top: 2px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  user-select: text;
}

.drawer-body {
  flex: 1;
  overflow-y: auto;
  padding: 4px 20px 24px;
}

.drawer-foot {
  padding: 12px 20px 14px;
  border-top: 1px solid var(--rule);
  background: var(--sunk);
}
</style>
