<script setup lang="ts">
// 一套 16px 线性图标，统一 1.5 线宽，圆头圆角。
const PATHS = {
  play: "M5 3.2v9.6L12.6 8z",
  stop: "M4.25 4.25h7.5v7.5h-7.5z",
  window: "M2.5 3.5h11v9h-11z M2.5 6h11 M6 9.25h4",
  edit: "M10.3 2.7l3 3-7.6 7.6H2.7v-3z M8.8 4.2l3 3",
  folder: "M1.75 4h4.5l1.5 1.5h6.5v7.25H1.75z",
  file: "M3.75 1.75h5.5l3 3v9.5h-8.5z M9.25 1.75v3h3",
  chip: "M4.5 4.5h7v7h-7z M6.5 2v2.5 M9.5 2v2.5 M6.5 11.5V14 M9.5 11.5V14 M2 6.5h2.5 M2 9.5h2.5 M11.5 6.5H14 M11.5 9.5H14",
  sliders: "M2.5 4.5h11 M2.5 8h11 M2.5 11.5h11",
  plus: "M8 3v10 M3 8h10",
  import: "M8 2v7.5 M4.75 6.25L8 9.5l3.25-3.25 M2.25 10.5v3.25h11.5V10.5",
  export: "M8 9.5V2 M4.75 5.25L8 2l3.25 3.25 M2.25 10.5v3.25h11.5V10.5",
  search: "M7 2.75a4.25 4.25 0 1 0 0 8.5a4.25 4.25 0 1 0 0-8.5z M10.1 10.1l3.4 3.4",
  dice: "M2.75 2.75h10.5v10.5H2.75z",
  copy: "M5.5 5.5h7.75v7.75H5.5z M2.75 10.5V2.75h7.75",
  terminal: "M1.75 2.75h12.5v10.5H1.75z M4.5 6l2.25 2L4.5 10 M8.5 10.25h3",
  trash: "M2.5 4.25h11 M6.25 4.25v-1.5h3.5v1.5 M3.9 4.25l.75 9.5h6.7l.75-9.5",
  shortcut: "M9.25 2.25h4.5v4.5 M13.75 2.25L7.75 8.25 M11.75 9.5v4.25h-9.5v-9.5H6.5",
  x: "M4 4l8 8 M12 4l-8 8",
  chevron: "M4 6.25l4 4 4-4",
  check: "M2.75 8.5l3.25 3.25 7.25-7.5",
  alert: "M8 2.25l6.25 11H1.75z M8 6.5v3",
  more: "",
} as const;

export type IconName = keyof typeof PATHS;

defineProps<{ name: IconName; size?: number }>();
</script>

<template>
  <svg
    class="icon"
    :width="size ?? 16"
    :height="size ?? 16"
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.5"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
  >
    <path v-if="PATHS[name]" :d="PATHS[name]" />
    <template v-if="name === 'sliders'">
      <circle cx="5.5" cy="4.5" r="1.6" fill="var(--icon-knob, currentColor)" />
      <circle cx="10.5" cy="8" r="1.6" fill="var(--icon-knob, currentColor)" />
      <circle cx="6.5" cy="11.5" r="1.6" fill="var(--icon-knob, currentColor)" />
    </template>
    <template v-else-if="name === 'dice'">
      <circle cx="5.5" cy="5.5" r=".9" fill="currentColor" stroke="none" />
      <circle cx="8" cy="8" r=".9" fill="currentColor" stroke="none" />
      <circle cx="10.5" cy="10.5" r=".9" fill="currentColor" stroke="none" />
    </template>
    <template v-else-if="name === 'more'">
      <circle cx="3.5" cy="8" r="1.1" fill="currentColor" stroke="none" />
      <circle cx="8" cy="8" r="1.1" fill="currentColor" stroke="none" />
      <circle cx="12.5" cy="8" r="1.1" fill="currentColor" stroke="none" />
    </template>
    <circle v-else-if="name === 'alert'" cx="8" cy="11.4" r=".75" fill="currentColor" stroke="none" />
  </svg>
</template>
