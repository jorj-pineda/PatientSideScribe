import type { CopyError } from "./sample-copy";

export const languages = ["en", "es"] as const;

export type Language = (typeof languages)[number];

export type Localized = Record<Language, string>;

export const languageNames: Localized = { en: "English", es: "Español" };

export type CopyTask = "saving" | "opening" | "deleting";

export type CopyMessage =
  | { kind: "error"; key: CopyError | "mismatch" }
  | { kind: "success"; key: "saved" | "opened" | "closed" | "deleted" };

type CopyMessages = {
  heading: string;
  about: string;
  lossWarning: string;
  newPassphrase: string;
  passphraseHint: string;
  repeatPassphrase: string;
  passphrase: string;
  save: string;
  reopen: string;
  close: string;
  delete: string;
  deleteTitle: string;
  deleteWarning: string;
  keep: string;
  confirmDelete: string;
  checkAgain: string;
  tasks: Record<CopyTask, string>;
  errors: Record<Extract<CopyMessage, { kind: "error" }>["key"], string>;
  successes: Record<Extract<CopyMessage, { kind: "success" }>["key"], string>;
};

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
  showingBundled: string;
  showingCopy: string;
  copy: CopyMessages;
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
    showingBundled: "You’re viewing the sample that comes with the app.",
    showingCopy: "You’re viewing the encrypted copy you reopened.",
    copy: {
      heading: "Encrypted copy",
      about:
        "You can keep one encrypted copy of this sample in the “Patient Side Scribe” folder in your home folder. The app does not upload it. Backup software may copy that folder.",
      lossWarning:
        "You need this passphrase to reopen the copy. The app does not store it and cannot reset it.",
      newPassphrase: "New passphrase",
      passphraseHint: "Use at least 12 characters. Several unrelated words work well.",
      repeatPassphrase: "Repeat the passphrase",
      passphrase: "Passphrase",
      save: "Save encrypted copy",
      reopen: "Reopen copy",
      close: "Close copy",
      delete: "Delete copy…",
      deleteTitle: "Delete the encrypted copy?",
      deleteWarning:
        "You cannot undo this. The sample that comes with the app stays. Backups made by other software are not deleted.",
      keep: "Keep copy",
      confirmDelete: "Delete copy",
      checkAgain: "Check again",
      tasks: {
        saving: "Encrypting and saving…",
        opening: "Opening the copy…",
        deleting: "Deleting the copy…",
      },
      errors: {
        mismatch: "The passphrases do not match. Type both again.",
        passphraseTooShort: "Use at least 12 characters. Type both passphrases again.",
        alreadySaved: "A copy already exists. It was not changed.",
        notSaved: "There is no saved copy.",
        cannotUnlock:
          "The copy did not open. Check the passphrase and try again. If you are sure it is right, the file may be damaged.",
        unreadable: "The copy is damaged or was made by another version of the app.",
        unsafeLocation:
          "The app found a link or an unexpected item where the copy belongs, so it changed nothing. Check the “Patient Side Scribe” folder in your home folder.",
        storage:
          "The app could not read or write the copy. Check your free disk space and folder permissions, then try again.",
      },
      successes: {
        saved: "Encrypted copy saved.",
        opened: "Copy reopened. The visit below comes from your encrypted copy.",
        closed: "Copy closed. The visit below is the sample that comes with the app.",
        deleted: "Encrypted copy deleted.",
      },
    },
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
    showingBundled: "Está viendo el ejemplo que viene con la aplicación.",
    showingCopy: "Está viendo la copia cifrada que volvió a abrir.",
    copy: {
      heading: "Copia cifrada",
      about:
        "Puede guardar una copia cifrada de este ejemplo en la carpeta «Patient Side Scribe» de su carpeta de inicio. La aplicación no la sube a internet. Un programa de copias de seguridad podría copiar esa carpeta.",
      lossWarning:
        "Necesita esta frase de contraseña para volver a abrir la copia. La aplicación no la guarda ni puede restablecerla.",
      newPassphrase: "Nueva frase de contraseña",
      passphraseHint:
        "Use al menos 12 caracteres. Varias palabras sin relación entre sí funcionan bien.",
      repeatPassphrase: "Repita la frase de contraseña",
      passphrase: "Frase de contraseña",
      save: "Guardar copia cifrada",
      reopen: "Volver a abrir la copia",
      close: "Cerrar la copia",
      delete: "Eliminar la copia…",
      deleteTitle: "¿Eliminar la copia cifrada?",
      deleteWarning:
        "No se puede deshacer. El ejemplo que viene con la aplicación se conserva. Las copias de seguridad hechas por otros programas no se eliminan.",
      keep: "Conservar la copia",
      confirmDelete: "Eliminar la copia",
      checkAgain: "Comprobar de nuevo",
      tasks: {
        saving: "Cifrando y guardando…",
        opening: "Abriendo la copia…",
        deleting: "Eliminando la copia…",
      },
      errors: {
        mismatch: "Las frases de contraseña no coinciden. Escriba ambas de nuevo.",
        passphraseTooShort:
          "Use al menos 12 caracteres. Escriba ambas frases de contraseña de nuevo.",
        alreadySaved: "Ya existe una copia. No se modificó.",
        notSaved: "No hay ninguna copia guardada.",
        cannotUnlock:
          "La copia no se abrió. Revise la frase de contraseña e inténtelo de nuevo. Si la frase es correcta, es posible que el archivo esté dañado.",
        unreadable: "La copia está dañada o se creó con otra versión de la aplicación.",
        unsafeLocation:
          "La aplicación encontró un enlace o un elemento inesperado en el lugar de la copia y no modificó nada. Revise la carpeta «Patient Side Scribe» de su carpeta de inicio.",
        storage:
          "La aplicación no pudo leer o escribir la copia. Revise el espacio libre y los permisos de la carpeta e inténtelo de nuevo.",
      },
      successes: {
        saved: "Copia cifrada guardada.",
        opened: "Copia abierta de nuevo. La consulta de abajo proviene de su copia cifrada.",
        closed:
          "Copia cerrada. La consulta de abajo es el ejemplo que viene con la aplicación.",
        deleted: "Copia cifrada eliminada.",
      },
    },
  },
};

export function preferredLanguage(tag: string): Language {
  return tag.toLowerCase().split("-")[0] === "es" ? "es" : "en";
}
