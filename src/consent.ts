import { invoke } from "@tauri-apps/api/core";
import { consentPromptVersion } from "./i18n";

/** Matches `ConsentError` in `src-tauri/src/consent.rs`. */
const consentErrors = ["notPending", "notAcknowledged", "unavailable"] as const;

export type ConsentError = (typeof consentErrors)[number];

export function toConsentError(error: unknown): ConsentError {
  return consentErrors.find((known) => known === error) ?? "unavailable";
}

export type ConsentPrompt = { attemptId: string; promptVersion: string };

export type PreviewReceipt = { confirmedAtUnixMs: number; promptVersion: string };

/** Fails if the wording in this interface is not the version Rust expects. */
export async function beginConsentPreview(): Promise<ConsentPrompt> {
  const prompt = await invoke<ConsentPrompt>("begin_consent_preview");
  if (prompt.promptVersion !== consentPromptVersion) {
    await cancelConsentPreview(prompt);
    throw new Error("Consent prompt version mismatch");
  }
  return prompt;
}

export const confirmConsentPreview = (prompt: ConsentPrompt, acknowledged: boolean) =>
  invoke<PreviewReceipt>("confirm_consent_preview", {
    confirmation: { ...prompt, acknowledged },
  });

export const cancelConsentPreview = ({ attemptId }: ConsentPrompt) =>
  invoke<void>("cancel_consent_preview", { attemptId });
