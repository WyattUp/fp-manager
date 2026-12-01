<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n, type MsgKey } from "../i18n";
import type { LaunchConfig } from "../types";
import LinesInput from "./LinesInput.vue";
import HistoryInput from "./HistoryInput.vue";

// 环境编辑和“新环境默认值”共用的启动参数表单。直接改传入对象的字段。
const props = defineProps<{ cfg: LaunchConfig; idPrefix: string }>();
const { t } = useI18n();

const SPOOFING: [string, MsgKey][] = [
  ["font", "lf.spoof.font"],
  ["audio", "lf.spoof.audio"],
  ["canvas", "lf.spoof.canvas"],
  ["clientrects", "lf.spoof.clientrects"],
  ["gpu", "lf.spoof.gpu"],
];
const TIMEZONES = [
  "America/Los_Angeles",
  "America/Denver",
  "America/Chicago",
  "America/New_York",
  "America/Toronto",
  "Europe/London",
  "Europe/Berlin",
  "Europe/Paris",
  "Asia/Shanghai",
  "Asia/Hong_Kong",
  "Asia/Tokyo",
  "Asia/Singapore",
  "Australia/Sydney",
];
const LANGS = ["en-US", "en-GB", "zh-CN", "zh-TW", "ja-JP", "de-DE", "fr-FR"];
const ACCEPT = ["en-US,en", "en-GB,en", "zh-CN,zh", "ja-JP,ja", "de-DE,de"];

const hardware = computed<number | string>({
  get: () => props.cfg.hardwareConcurrency ?? "",
  set: (v) => {
    if (typeof v === "string" && v.trim() === "") {
      props.cfg.hardwareConcurrency = null;
      return;
    }
    const n = typeof v === "number" ? v : Number(v);
    props.cfg.hardwareConcurrency = Number.isFinite(n) ? n : null;
  },
});

const hcInvalid = computed(() => {
  const hc = props.cfg.hardwareConcurrency;
  return hc !== null && !(Number.isInteger(hc) && hc >= 1 && hc <= 128);
});

const advancedCount = computed(() => {
  let count = 0;
  if (props.cfg.platformVersion.trim()) count++;
  if (props.cfg.brandVersion.trim()) count++;
  if (props.cfg.hardwareConcurrency !== null) count++;
  if (props.cfg.disableSpoofing.length > 0) count++;
  return count;
});

const advOpen = ref(hcInvalid.value);
const extraOpen = ref(false);

watch(hcInvalid, (bad) => {
  if (bad) advOpen.value = true;
});

const id = (k: string) => `${props.idPrefix}-${k}`;
</script>

<template>
  <section class="section">
    <h3>{{ t("lf.fingerprint") }}</h3>
    <div class="fields">
      <slot name="fingerprint-lead" />
      <div class="field">
        <label :for="id('platform')">{{ t("lf.platform") }} <span class="flag">--fingerprint-platform</span></label>
        <select :id="id('platform')" v-model="cfg.platform" class="select">
          <option value="">{{ t("lf.followHost") }}</option>
          <option value="windows">windows</option>
          <option value="linux">linux</option>
          <option value="macos">macos</option>
        </select>
      </div>
      <div class="field">
        <label :for="id('brand')">{{ t("lf.brand") }} <span class="flag">--fingerprint-brand</span></label>
        <select :id="id('brand')" v-model="cfg.brand" class="select">
          <option value="">{{ t("lf.defaultChrome") }}</option>
          <option value="Chrome">Chrome</option>
          <option value="Edge">Edge</option>
          <option value="Opera">Opera</option>
          <option value="Vivaldi">Vivaldi</option>
        </select>
      </div>

      <details
        class="fold field wide"
        :open="advOpen"
        @toggle="advOpen = ($event.target as HTMLDetailsElement).open"
      >
        <summary>
          <span class="fold-title">{{ t("lf.advSummary") }}</span>
          <span v-if="advancedCount" class="fold-badge mono">{{ t("lf.advCount", { count: advancedCount }) }}</span>
          <span v-else class="fold-badge muted">{{ t("lf.advDefault") }}</span>
        </summary>
        <div class="fold-body fields">
          <div class="field">
            <label :for="id('pv')">{{ t("lf.platformVer") }} <span class="flag">--fingerprint-platform-version</span></label>
            <HistoryInput :id="id('pv')" v-model="cfg.platformVersion" field="platformVersion" :placeholder="t('lf.platformVerPlaceholder')" />
          </div>
          <div class="field">
            <label :for="id('bv')">{{ t("lf.brandVer") }} <span class="flag">--fingerprint-brand-version</span></label>
            <HistoryInput :id="id('bv')" v-model="cfg.brandVersion" field="brandVersion" :placeholder="t('lf.brandVerPlaceholder')" />
          </div>
          <div class="field wide">
            <label :for="id('hc')">{{ t("lf.hc") }} <span class="flag">--fingerprint-hardware-concurrency</span></label>
            <input
              :id="id('hc')"
              v-model="hardware"
              class="input mono hc-input"
              type="number"
              min="1"
              max="128"
              :placeholder="t('lf.hcPlaceholder')"
              :aria-invalid="hcInvalid"
            />
            <p v-if="hcInvalid" class="hint error">{{ t("editor.hcInvalid") }}</p>
          </div>
          <fieldset class="field wide spoof">
            <legend>{{ t("lf.disableSpoofing") }} <span class="flag">--disable-spoofing</span></legend>
            <label v-for="[key, msgKey] in SPOOFING" :key="key" class="check">
              <input v-model="cfg.disableSpoofing" type="checkbox" :value="key" />
              {{ t(msgKey) }}
            </label>
          </fieldset>
        </div>
      </details>
    </div>
  </section>

  <section class="section">
    <h3>{{ t("lf.netRegion") }}</h3>
    <div class="fields">
      <div class="field wide">
        <label :for="id('proxy')">{{ t("lf.proxy") }} <span class="flag">--proxy-server</span></label>
        <HistoryInput :id="id('proxy')" v-model="cfg.proxy" field="proxy" :placeholder="t('lf.proxyPlaceholder')" />
        <p class="hint">{{ t("lf.proxyHint") }}</p>
      </div>
      <div class="field">
        <label :for="id('lang')">{{ t("lf.lang") }} <span class="flag">--lang</span></label>
        <HistoryInput :id="id('lang')" v-model="cfg.lang" field="lang" :presets="LANGS" :placeholder="t('lf.langPlaceholder')" />
      </div>
      <div class="field">
        <label :for="id('al')">{{ t("lf.acceptLang") }} <span class="flag">--accept-lang</span></label>
        <HistoryInput :id="id('al')" v-model="cfg.acceptLang" field="acceptLang" :presets="ACCEPT" :placeholder="t('lf.acceptLangPlaceholder')" />
      </div>
      <div class="field wide">
        <label :for="id('tz')">{{ t("lf.timezone") }} <span class="flag">--timezone</span></label>
        <HistoryInput
          :id="id('tz')"
          v-model="cfg.timezone"
          field="timezone"
          :presets="TIMEZONES"
          :placeholder="t('lf.timezonePlaceholder')"
        />
      </div>
    </div>
  </section>

  <section class="section">
    <h3>{{ t("lf.startup") }}</h3>
    <div class="fields">
      <div class="field wide">
        <label :for="id('urls')">{{ t("lf.startUrls") }}</label>
        <LinesInput :id="id('urls')" v-model="cfg.startUrls" :placeholder="t('lf.startUrlsPlaceholder')" />
      </div>
      <details
        class="fold field wide"
        :open="extraOpen"
        @toggle="extraOpen = ($event.target as HTMLDetailsElement).open"
      >
        <summary>
          <span class="fold-title">{{ t("lf.extraArgs") }}</span>
          <span v-if="cfg.extraArgs.length" class="fold-badge mono">{{ t("lf.extraLines", { count: cfg.extraArgs.length }) }}</span>
          <span v-else class="fold-badge muted">{{ t("lf.extraEmpty") }}</span>
        </summary>
        <div class="fold-body">
          <div class="field wide">
            <LinesInput :id="id('extra')" v-model="cfg.extraArgs" :placeholder="t('lf.extraPlaceholder')" />
          </div>
        </div>
      </details>
    </div>
  </section>
</template>

<style scoped>
.hc-input {
  max-width: 180px;
}
</style>
