import { invoke } from "@tauri-apps/api/core";

/** Matches `ModelKind` in `src-tauri/src/models.rs`. The app works without "overlap". */
export type ModelKind = "speech" | "overlap";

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
export const hasModel = (kind: ModelKind) => invoke<boolean>("has_model", { kind });

/** Opens the system file picker, then copies and checks the chosen file. */
export const importModel = (kind: ModelKind) => invoke<void>("import_model", { kind });

export const verifyModel = (kind: ModelKind) => invoke<void>("verify_model", { kind });

export const cancelModelTask = () => invoke<void>("cancel_model_task");
