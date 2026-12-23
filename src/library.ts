import { invoke } from "@tauri-apps/api/core";
import type { Interruption } from "./recording";

/** Matches `LibraryError` in `src-tauri/src/saved_visits.rs`. */
const libraryErrors = [
  "recording",
  "busy",
  "locked",
  "cannotUnlock",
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

/** Hints from file names and dates. Nothing here has been decrypted or checked. */
export type ListedVisit = {
  id: string;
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

export const listVisits = () => invoke<Listing>("list_visits");

export const unlockVisit = (visitId: string, passphrase: string) =>
  invoke<VisitDetails>("unlock_visit", { visitId, passphrase });

export const lockVisit = () => invoke<void>("lock_visit");

export const deleteVisit = (visitId: string) => invoke<void>("delete_visit", { visitId });

export const playVisit = (visitId: string) => invoke<Playback>("play_visit", { visitId });

export const pauseVisit = () => invoke<void>("pause_visit");

export const seekVisit = (visitId: string, positionMs: number) =>
  invoke<Playback>("seek_visit", { visitId, positionMs });

export const playbackStatus = (visitId: string) =>
  invoke<Playback>("playback_status", { visitId });
