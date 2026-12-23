import type { Localized } from "./i18n";

export type SampleVisit = {
  title: Localized;
  clinicianName: Localized;
  date: string;
  durationSeconds: number;
  segments: readonly {
    startSeconds: number;
    speaker: "clinician" | "patient";
    text: Localized;
  }[];
};

export function clock(totalSeconds: number) {
  const pad = (value: number) => String(value).padStart(2, "0");
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = pad(totalSeconds % 60);
  return hours > 0 ? `${hours}:${pad(minutes)}:${seconds}` : `${minutes}:${seconds}`;
}

export const clockMs = (milliseconds: number) => clock(Math.floor(milliseconds / 1000));
