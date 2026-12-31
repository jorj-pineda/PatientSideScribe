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
  "notSaved",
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
  | { state: "done" }
  | { state: "failed"; error: TranscriptionError };

export type OverlapInterval = { startMs: number; endMs: number };

/** Matches `Overlap` in `src-tauri/src/overlap.rs`. Finding nothing proves nothing. */
export type Overlap =
  | { state: "skipped" | "unavailable" }
  | { state: "completed"; intervals: OverlapInterval[] };

/** Matches `SavedTranscript` in `src-tauri/src/transcript_file.rs`. */
export type SavedTranscript =
  | { state: "none" }
  | {
      state: "ready";
      language: SpokenLanguage;
      entries: TranscriptEntry[];
      overlap: Overlap;
    }
  | { state: "unreadable" };

export const startTranscription = (
  visitId: string,
  language: SpokenLanguage,
  checkOverlap: boolean,
) => invoke<void>("start_transcription", { visitId, language, checkOverlap });

/** `null` if this visit has no transcription that is running or has just ended. */
export const transcriptionStatus = (visitId: string) =>
  invoke<TranscriptionStatus | null>("transcription_status", { visitId });

/** Returns how the transcription ended if it was too late to cancel it. */
export const cancelTranscription = (visitId: string) =>
  invoke<TranscriptionStatus | null>("cancel_transcription", { visitId });

/** Keeps the library open, as using the player does. */
export const transcriptUsed = (visitId: string) =>
  invoke<void>("transcript_used", { visitId });

export const savedTranscript = (visitId: string) =>
  invoke<SavedTranscript>("saved_transcript", { visitId });
