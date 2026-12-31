import { invoke } from "@tauri-apps/api/core";

/** What people spoke in the visit. The interface language does not decide it. */
export const spokenLanguages = ["auto", "en", "es"] as const;

export type SpokenLanguage = (typeof spokenLanguages)[number];

/** Matches `TranscriptionError` in `src-tauri/src/transcription.rs`. */
const transcriptionErrors = [
  "locked",
  "noAudio",
  "outOfMemory",
  "failed",
  "recording",
  "busy",
  "canceled",
  "notInstalled",
  "changed",
  "unsafeLocation",
  "storage",
] as const;

export type TranscriptionError = (typeof transcriptionErrors)[number];

export function toTranscriptionError(error: unknown): TranscriptionError {
  return transcriptionErrors.find((known) => known === error) ?? "failed";
}

/** Times count from the start of the visit, like playback positions. */
export type TranscriptEntry = { startMs: number; endMs: number } & (
  | { kind: "speech"; text: string }
  | { kind: "gap" }
);

/** Matches `Status` in `src-tauri/src/transcription.rs`. */
export type TranscriptionStatus =
  | { state: "loading" }
  | { state: "transcribing"; percent: number }
  | { state: "done"; entries: TranscriptEntry[] }
  | { state: "failed"; error: TranscriptionError };

export const startTranscription = (visitId: string, language: SpokenLanguage) =>
  invoke<void>("start_transcription", { visitId, language });

/** `null` if nothing was started since the visit was unlocked. */
export const transcriptionStatus = (visitId: string) =>
  invoke<TranscriptionStatus | null>("transcription_status", { visitId });

export const cancelTranscription = (visitId: string) =>
  invoke<void>("cancel_transcription", { visitId });
