import { invoke } from "@tauri-apps/api/core";
import type {
  History,
  HistoryField,
  ImportReport,
  LaunchOutcome,
  Profile,
  Runtime,
  Settings,
  Snapshot,
} from "./types";

export type PathTarget = "kernel" | "profilesRoot" | "config" | "profile";

export const KERNEL_RELEASES_URL = "https://github.com/adryfish/fingerprint-chromium/releases";
export const REPO_URL = "https://github.com/WyattUp/fp-manager";

export const api = {
  snapshot: () => invoke<Snapshot>("get_snapshot"),
  runtime: () => invoke<Runtime>("get_runtime"),
  launch: (id: string) => invoke<LaunchOutcome>("launch_profile", { id }),
  close: (id: string) => invoke<void>("close_profile", { id }),
  forceClose: (id: string) => invoke<void>("force_close_profile", { id }),
  newDraft: () => invoke<Profile>("new_draft"),
  cloneDraft: (id: string) => invoke<Profile>("clone_draft", { id }),
  adoptDraft: (path: string) => invoke<Profile>("adopt_draft", { path }),
  randomSeed: () => invoke<number>("random_seed"),
  saveProfile: (profile: Profile) => invoke<Profile>("save_profile", { profile }),
  deleteProfile: (id: string, deleteData: boolean) =>
    invoke<void>("delete_profile", { id, deleteData }),
  previewCommand: (profile: Profile) => invoke<string>("preview_command", { profile }),
  importBats: (paths: string[]) => invoke<ImportReport>("import_bats", { paths }),
  exportBackup: (path: string) => invoke<number>("export_backup", { path }),
  importBackup: (path: string) => invoke<ImportReport>("import_backup", { path }),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  setLanguage: (language: string) => invoke<Settings>("set_language", { language }),
  forgetHistory: (field: HistoryField, value: string) => invoke<History>("forget_history", { field, value }),
  openPath: (target: PathTarget, id?: string) => invoke<void>("open_path", { target, id }),
  openExternal: (url: string) => invoke<void>("open_external", { url }),
  createShortcut: (id: string) => invoke<string>("create_shortcut", { id }),
};

/** 后端命令的错误是字符串；其它异常取 message。 */
export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}

export const SEED_MAX = 2147483647;

export function validSeed(n: unknown): n is number {
  return typeof n === "number" && Number.isInteger(n) && n >= 1 && n <= SEED_MAX;
}

export function validHardwareConcurrency(n: number | null): boolean {
  return n === null || (Number.isInteger(n) && n >= 1 && n <= 128);
}
