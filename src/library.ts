import { invoke } from "@tauri-apps/api/core";
import type { Interruption } from "./recording";
import type { TranscriptionStatus } from "./transcription";

/** Matches `KeyError` in `src-tauri/src/library_key.rs`. */
const keyErrors = [
  "recording",
  "busy",
  "locked",
  "passphraseTooShort",
  "wrongCode",
  "noSetup",
  "notSetUp",
  "alreadySetUp",
  "visitsNeedKey",
  "cannotUnlock",
  "unreadable",
  "incomplete",
  "mismatched",
  "inUse",
  "unsafeLocation",
  "notConfirmed",
  "storage",
] as const;

export type KeyError = (typeof keyErrors)[number];

export function toKeyError(error: unknown): KeyError {
  return keyErrors.find((known) => known === error) ?? "storage";
}

/** Matches `KeyState` in `src-tauri/src/library_key.rs`. */
export type KeyState =
  | "none"
  | "visitsNeedKey"
  | "ready"
  | "repairable"
  | "readOnly"
  | "incomplete"
  | "mismatched";

/** Matches `LibraryView` in `src-tauri/src/library.rs`. */
export type LibraryView = {
  keyState: KeyState;
  unlocked: boolean;
  /** Still reported while the library is locked, without any text. */
  transcription: { visitId: string; status: TranscriptionStatus } | null;
};

/** Matches `LibraryError` in `src-tauri/src/saved_visits.rs`. */
const libraryErrors = [
  "recording",
  "busy",
  "locked",
  "cannotUnlock",
  "otherLibrary",
  "unreadable",
  "notFound",
  "inUse",
  "unsafeLocation",
  "unexpectedItems",
  "partlyDeleted",
  "storage",
] as const;

export type LibraryError = (typeof libraryErrors)[number];

export function toLibraryError(error: unknown): LibraryError {
  return libraryErrors.find((known) => known === error) ?? "storage";
}

/** What opens a visit. Versions 1 and 2 have a passphrase of their own. */
export type VisitKey = "library" | "passphrase" | "unknown";

/** Hints from file names and dates. Nothing here has been decrypted or checked. */
export type ListedVisit = {
  id: string;
  key: VisitKey;
  fileDateUnixMs: number | null;
  audioFiles: number;
  maxDurationMs: number;
  hasEndFile: boolean;
};

export type Listing = { visits: ListedVisit[]; skipped: number };

export type VisitEnding =
  | { kind: "stopped" }
  | { kind: "interrupted"; reason: Interruption }
  | { kind: "noRecord" }
  | { kind: "unreadableRecord" };

export type VisitDetails = {
  id: string;
  key: VisitKey;
  confirmedAtUnixMs: number;
  promptVersion: string;
  ending: VisitEnding;
  durationMs: number;
  possibleGaps: number;
  playable: boolean;
  missingParts: number;
  mismatched: boolean;
};

/** Matches `Playback` in `src-tauri/src/playback.rs`, which owns it. */
export type Playback = { positionMs: number } & (
  | { state: "paused" | "playing" | "finished" | "outputLost" }
  | { state: "unreadable"; untilMs: number }
);

export const libraryStatus = () => invoke<LibraryView>("library_status");

/** Returns the recovery code. Nothing is saved until it is typed back. */
export const beginLibrarySetup = (passphrase: string) =>
  invoke<string>("begin_library_setup", { passphrase });

export const finishLibrarySetup = (code: string) =>
  invoke<void>("finish_library_setup", { code });

export const cancelLibrarySetup = () => invoke<void>("cancel_library_setup");

export const unlockLibrary = (passphrase: string) =>
  invoke<void>("unlock_library", { passphrase });

export const lockLibrary = () => invoke<void>("lock_library");

export const resetLibraryPassphrase = (code: string, passphrase: string) =>
  invoke<void>("reset_library_passphrase", { code, passphrase });

export const listVisits = () => invoke<Listing>("list_visits");

/** Only a visit with its own passphrase needs one here. */
export const openVisit = (visitId: string, passphrase: string | null) =>
  invoke<VisitDetails>("open_visit", { visitId, passphrase });

export const closeVisit = () => invoke<void>("close_visit");

export const deleteVisit = (visitId: string) => invoke<void>("delete_visit", { visitId });

/** Needs no secret, so ask for a separate confirmation first. */
export const deleteLockedVisit = (visitId: string) =>
  invoke<void>("delete_locked_visit", { visitId });

export const playVisit = (visitId: string) => invoke<Playback>("play_visit", { visitId });

export const pauseVisit = () => invoke<void>("pause_visit");

export const seekVisit = (visitId: string, positionMs: number) =>
  invoke<Playback>("seek_visit", { visitId, positionMs });

export const playbackStatus = (visitId: string) =>
  invoke<Playback>("playback_status", { visitId });
