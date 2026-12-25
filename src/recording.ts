import { invoke } from "@tauri-apps/api/core";
import { consentPromptVersion } from "./i18n";

/** Matches `StartError` and `ConsentError` in `src-tauri/src`. */
const startErrors = [
  "alreadyRecording",
  "passphraseTooShort",
  "notPending",
  "notAcknowledged",
  "unavailable",
] as const;

export type StartError = (typeof startErrors)[number];

export function toStartError(error: unknown): StartError {
  return startErrors.find((known) => known === error) ?? "unavailable";
}

/** Matches `Interruption` in `src-tauri/src/recording.rs`. */
export type Interruption =
  | "permissionDenied"
  | "noMicrophone"
  | "deviceLost"
  | "inputGap"
  | "overloaded"
  | "storage"
  | "appClosed"
  | "reloaded"
  | "nothingRecorded"
  | "unexpected";

export type SavedVisit = {
  folder: string;
  confirmedAtUnixMs: number;
  promptVersion: string;
  durationMs: number;
  possibleGaps: number;
};

type Progress = {
  elapsedMs: number;
  level: number;
  quiet: boolean;
  possibleGaps: number;
  maySleep: boolean;
};

export type ActiveStatus = (
  | { phase: "starting" }
  | ({ phase: "recording" | "stopping" } & Progress)
) & {
  indicatorFailed?: boolean;
};

export type EndedStatus =
  | { phase: "finished"; saved: SavedVisit }
  | { phase: "interrupted"; reason: Interruption; saved: SavedVisit | null };

/** Matches `RecordingView` in `src-tauri/src/main.rs`. */
export type RecordingStatus = { phase: "idle" } | ActiveStatus | EndedStatus;

export function isActive(status: RecordingStatus): status is ActiveStatus {
  return (
    status.phase === "starting" ||
    status.phase === "recording" ||
    status.phase === "stopping"
  );
}

export type ConsentPrompt = { attemptId: string; promptVersion: string };

/** Fails if the wording in this interface is not the version Rust expects. */
export async function beginConsent(): Promise<ConsentPrompt> {
  const prompt = await invoke<ConsentPrompt>("begin_recording_consent");
  if (prompt.promptVersion !== consentPromptVersion) {
    await cancelConsent(prompt);
    throw new Error("Consent prompt version mismatch");
  }
  return prompt;
}

export const cancelConsent = ({ attemptId }: ConsentPrompt) =>
  invoke<void>("cancel_recording_consent", { attemptId });

/** The microphone that a recording would use now, or null if there is none. */
export const microphoneName = () => invoke<string | null>("microphone_name");

export const startRecording = (
  prompt: ConsentPrompt,
  acknowledged: boolean,
  passphrase: string,
) => invoke<void>("start_recording", { confirmation: { ...prompt, acknowledged }, passphrase });

export const stopRecording = () => invoke<void>("stop_recording");

export const recordingStatus = () => invoke<RecordingStatus>("recording_status");
