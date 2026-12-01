// 与 src-tauri 里的 serde 结构一一对应（camelCase）。

export interface LaunchConfig {
  platform: string;
  platformVersion: string;
  brand: string;
  brandVersion: string;
  hardwareConcurrency: number | null;
  lang: string;
  acceptLang: string;
  timezone: string;
  proxy: string;
  disableSpoofing: string[];
  startUrls: string[];
  extraArgs: string[];
}

export interface Profile extends LaunchConfig {
  id: string;
  name: string;
  group: string;
  notes: string;
  seed: number;
  userDataDir: string;
  /** 为空时用设置里的内核。 */
  kernelPath: string;
  createdAt: number;
  lastLaunchedAt: number | null;
}

export interface Settings {
  kernelPath: string;
  profilesRoot: string;
  closeToTray: boolean;
  language: string;
  defaults: LaunchConfig;
}

export interface OrphanDir {
  path: string;
  name: string;
  seedHint: number | null;
}

/** 带输入历史的字段，名字同 LaunchConfig。 */
export type HistoryField = "lang" | "acceptLang" | "timezone" | "proxy" | "platformVersion" | "brandVersion";
/** 字段 → 最近用过的值，新的在前。 */
export type History = Partial<Record<HistoryField, string[]>>;

export interface Snapshot {
  settings: Settings;
  profiles: Profile[];
  orphans: OrphanDir[];
  configPath: string;
  history: History;
  loadError: string | null;
  appVersion: string;
}

export type ProfileStatus =
  | { state: "stopped" }
  | { state: "running"; pid: number }
  | { state: "foreign"; pid: number; exe: string };

export interface KernelInfo {
  path: string;
  exists: boolean;
  version: string | null;
}

export interface Runtime {
  statuses: Record<string, ProfileStatus>;
  kernel: KernelInfo;
}

export type LaunchOutcome = "launched" | "focused" | "newWindow";

export interface ImportReport {
  imported: string[];
  skipped: { file: string; reason: string }[];
}

export interface Toast {
  kind: "error" | "info";
  text: string;
}

export type SortKey = "state" | "name" | "seed" | "lastLaunchedAt";
export type RowAction = "copy" | "clone" | "openDir" | "shortcut" | "forceClose";
