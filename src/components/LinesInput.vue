<script setup lang="ts">
import { ref, watch } from "vue";

// 一行一项的多行输入。自己保留原文，避免输入换行时被立刻折叠。
const props = defineProps<{ modelValue: string[]; id?: string; placeholder?: string; rows?: number }>();
const emit = defineEmits<{ "update:modelValue": [string[]] }>();

const parse = (s: string) =>
  s
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);

const text = ref(props.modelValue.join("\n"));

watch(
  () => props.modelValue,
  (v) => {
    if (parse(text.value).join("\n") !== v.join("\n")) text.value = v.join("\n");
  },
);

function onInput(e: Event) {
  text.value = (e.target as HTMLTextAreaElement).value;
  emit("update:modelValue", parse(text.value));
}
</script>

<template>
  <textarea
    :id="id"
    class="textarea mono"
    :rows="rows ?? 3"
    :value="text"
    :placeholder="placeholder"
    spellcheck="false"
    @input="onInput"
  />
</template>
