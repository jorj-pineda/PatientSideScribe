import { invoke } from "@tauri-apps/api/core";

/** Matches `ModelError` in `src-tauri/src/models.rs`. */
const modelErrors = [
  "recording",
  "busy",
  "canceled",
  "pickerFailed",
  "notAFile",
  "sourceUnreadable",
  "incomplete",
  "wrongFile",
  "notInstalled",
  "changed",
  "diskFull",
  "unsafeLocation",
  "storage",
] as const;

export type ModelError = (typeof modelErrors)[number];

export function toModelError(error: unknown): ModelError {
  return modelErrors.find((known) => known === error) ?? "storage";
}

/** Whether a file is there, not whether it is the right one. */
export const hasModel = () => invoke<boolean>("has_model");

/** Opens the system file picker, then copies and checks the chosen file. */
export const importModel = () => invoke<void>("import_model");

export const verifyModel = () => invoke<void>("verify_model");

export const cancelModelTask = () => invoke<void>("cancel_model_task");
