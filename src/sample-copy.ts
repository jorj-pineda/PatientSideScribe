import { invoke } from "@tauri-apps/api/core";
import type { SampleVisit } from "./visit";

/** Matches `CopyError` in `src-tauri/src/sample_copy.rs`. */
const copyErrors = [
  "passphraseTooShort",
  "alreadySaved",
  "notSaved",
  "cannotUnlock",
  "unreadable",
  "unsafeLocation",
  "storage",
] as const;

export type CopyError = (typeof copyErrors)[number];

export function toCopyError(error: unknown): CopyError {
  return copyErrors.find((known) => known === error) ?? "storage";
}

export const hasSampleCopy = () => invoke<boolean>("has_sample_copy");

export const saveSampleCopy = (passphrase: string) =>
  invoke<void>("save_sample_copy", { passphrase });

export const reopenSampleCopy = (passphrase: string) =>
  invoke<SampleVisit>("reopen_sample_copy", { passphrase });

export const deleteSampleCopy = () => invoke<void>("delete_sample_copy");
