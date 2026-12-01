<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { LaunchConfig } from "../types";
import LinesInput from "./LinesInput.vue";
import HistoryInput from "./HistoryInput.vue";

// 环境编辑和“新环境默认值”共用的启动参数表单。直接改传入对象的字段。
const props = defineProps<{ cfg: LaunchConfig; idPrefix: string }>();

const SPOOFING: [string, string][] = [
  ["font", "字体"],
  ["audio", "音频"],
  ["canvas", "Canvas"],
  ["clientrects", "ClientRects"],
  ["gpu", "GPU"],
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
    <h3>指纹</h3>
    <div class="fields">
      <slot name="fingerprint-lead" />
      <div class="field">
        <label :for="id('platform')">平台 <span class="flag">--fingerprint-platform</span></label>
        <select :id="id('platform')" v-model="cfg.platform" class="select">
          <option value="">不指定（跟随本机）</option>
          <option value="windows">windows</option>
          <option value="linux">linux</option>
          <option value="macos">macos</option>
        </select>
      </div>
      <div class="field">
        <label :for="id('brand')">浏览器品牌 <span class="flag">--fingerprint-brand</span></label>
        <select :id="id('brand')" v-model="cfg.brand" class="select">
          <option value="">不指定（Chrome）</option>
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
          <span class="fold-title">进阶指纹参数（版本、CPU 核数、关闭伪装）</span>
          <span v-if="advancedCount" class="fold-badge mono">已设 {{ advancedCount }} 项</span>
          <span v-else class="fold-badge muted">全部默认</span>
        </summary>
        <div class="fold-body fields">
          <div class="field">
            <label :for="id('pv')">平台版本 <span class="flag">--fingerprint-platform-version</span></label>
            <HistoryInput :id="id('pv')" v-model="cfg.platformVersion" field="platformVersion" placeholder="留空用内核默认" />
          </div>
          <div class="field">
            <label :for="id('bv')">品牌版本 <span class="flag">--fingerprint-brand-version</span></label>
            <HistoryInput :id="id('bv')" v-model="cfg.brandVersion" field="brandVersion" placeholder="留空用内核版本" />
          </div>
          <div class="field wide">
            <label :for="id('hc')">CPU 核数 <span class="flag">--fingerprint-hardware-concurrency</span></label>
            <input
              :id="id('hc')"
              v-model="hardware"
              class="input mono hc-input"
              type="number"
              min="1"
              max="128"
              placeholder="留空随种子"
              :aria-invalid="hcInvalid"
            />
            <p v-if="hcInvalid" class="hint error">CPU 核数要在 1 到 128 之间，或留空</p>
          </div>
          <fieldset class="field wide spoof">
            <legend>关闭这些伪装 <span class="flag">--disable-spoofing</span></legend>
            <label v-for="[key, label] in SPOOFING" :key="key" class="check">
              <input v-model="cfg.disableSpoofing" type="checkbox" :value="key" />
              {{ label }}
            </label>
          </fieldset>
        </div>
      </details>
    </div>
  </section>

  <section class="section">
    <h3>网络与地区</h3>
    <div class="fields">
      <div class="field wide">
        <label :for="id('proxy')">代理 <span class="flag">--proxy-server</span></label>
        <HistoryInput :id="id('proxy')" v-model="cfg.proxy" field="proxy" placeholder="如 socks5://127.0.0.1:1080，留空直连" />
        <p class="hint">内核不支持带账号密码的代理；需要认证时先在本机代理软件里转成无认证端口。</p>
      </div>
      <div class="field">
        <label :for="id('lang')">界面语言 <span class="flag">--lang</span></label>
        <HistoryInput :id="id('lang')" v-model="cfg.lang" field="lang" :presets="LANGS" placeholder="如 en-US" />
      </div>
      <div class="field">
        <label :for="id('al')">Accept-Language <span class="flag">--accept-lang</span></label>
        <HistoryInput :id="id('al')" v-model="cfg.acceptLang" field="acceptLang" :presets="ACCEPT" placeholder="如 en-US,en" />
      </div>
      <div class="field wide">
        <label :for="id('tz')">时区 <span class="flag">--timezone</span></label>
        <HistoryInput
          :id="id('tz')"
          v-model="cfg.timezone"
          field="timezone"
          :presets="TIMEZONES"
          placeholder="如 America/Los_Angeles，留空跟随本机"
        />
      </div>
    </div>
  </section>

  <section class="section">
    <h3>启动</h3>
    <div class="fields">
      <div class="field wide">
        <label :for="id('urls')">启动时打开的网址</label>
        <LinesInput :id="id('urls')" v-model="cfg.startUrls" placeholder="一行一个，例如 https://example.com" />
      </div>
      <details
        class="fold field wide"
        :open="extraOpen"
        @toggle="extraOpen = ($event.target as HTMLDetailsElement).open"
      >
        <summary>
          <span class="fold-title">额外启动参数</span>
          <span v-if="cfg.extraArgs.length" class="fold-badge mono">已填 {{ cfg.extraArgs.length }} 行</span>
          <span v-else class="fold-badge muted">未填</span>
        </summary>
        <div class="fold-body">
          <div class="field wide">
            <LinesInput :id="id('extra')" v-model="cfg.extraArgs" placeholder="一行一个，原样追加，例如 --start-maximized" />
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
