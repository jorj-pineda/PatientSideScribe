export const languages = ["en", "es"] as const;

export type Language = (typeof languages)[number];

export type Localized = Record<Language, string>;

export const languageNames: Localized = { en: "English", es: "Español" };

type Messages = {
  language: string;
  sampleTitle: string;
  sampleNotice: string;
  date: string;
  clinician: string;
  length: string;
  transcript: string;
  transcriptNote: string;
  speakers: { clinician: string; patient: string };
};

export const messages: Record<Language, Messages> = {
  en: {
    language: "Language",
    sampleTitle: "Synthetic sample",
    sampleNotice:
      "The people, condition, and medicine in this visit are made up. This build cannot record.",
    date: "Date",
    clinician: "Clinician",
    length: "Length",
    transcript: "Transcript",
    transcriptNote: "Times show when each person spoke. This sample has no audio.",
    speakers: { clinician: "Clinician", patient: "Patient" },
  },
  es: {
    language: "Idioma",
    sampleTitle: "Ejemplo ficticio",
    sampleNotice:
      "Las personas, la enfermedad y el medicamento de esta consulta son inventados. Esta versión no puede grabar.",
    date: "Fecha",
    clinician: "Profesional de salud",
    length: "Duración",
    transcript: "Transcripción",
    transcriptNote:
      "Los tiempos indican cuándo habló cada persona. Este ejemplo no tiene audio.",
    speakers: { clinician: "Profesional de salud", patient: "Paciente" },
  },
};

export function preferredLanguage(tag: string): Language {
  return tag.toLowerCase().split("-")[0] === "es" ? "es" : "en";
}
