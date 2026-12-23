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
