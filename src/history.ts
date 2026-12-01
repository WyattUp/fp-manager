import type { ComputedRef, InjectionKey } from "vue";
import type { History, HistoryField } from "./types";

/** App 提供输入历史和“删掉一条历史”，带历史的输入框注入使用。 */
export interface HistoryContext {
  history: ComputedRef<History>;
  forget: (field: HistoryField, value: string) => void;
}

export const historyKey: InjectionKey<HistoryContext> = Symbol("history");
