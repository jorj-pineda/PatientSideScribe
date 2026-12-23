import type { ActiveStatus, Interruption, StartError } from "./recording";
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

/**
 * Identifies the prompt wording in both languages. Change it here and in
 * `src-tauri/src/consent.rs` whenever that wording changes.
 */
export const consentPromptVersion = "recording-1";

type RecordingMessages = {
  heading: string;
  about: string;
  open: string;
  openAnother: string;
  title: string;
  notice: string;
  passphraseHeading: string;
  lossWarning: string;
  askHeading: string;
  ask: string;
  suggestion: string;
  script: string;
  refusal: string;
  acknowledgment: string;
  decline: string;
  start: string;
  declined: string;
  startErrors: Record<StartError, string>;
  phases: Record<ActiveStatus["phase"], string>;
  phaseNotes: Record<ActiveStatus["phase"], string>;
  cancelStart: string;
  stop: string;
  stopFailed: string;
  level: string;
  quiet: string;
  possibleGaps: string;
  finishedTitle: string;
  interruptedTitle: string;
  nothingRecordedTitle: string;
  interruptions: Record<Interruption, string>;
  askAgain: string;
  saved: (length: string) => string;
  consentRecord: (time: string, promptVersion: string) => string;
  folder: string;
  noPlayback: string;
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
  recording: RecordingMessages;
  copy: CopyMessages;
};

export const messages: Record<Language, Messages> = {
  en: {
    language: "Language",
    sampleTitle: "Synthetic sample",
    sampleNotice:
      "The people, condition, and medicine in this visit are made up. It is not one of your recordings.",
    date: "Date",
    clinician: "Clinician",
    length: "Length",
    transcript: "Transcript",
    transcriptNote: "Times show when each person spoke. This sample has no audio.",
    speakers: { clinician: "Clinician", patient: "Patient" },
    showingBundled: "You’re viewing the sample that comes with the app.",
    showingCopy: "You’re viewing the encrypted copy you reopened.",
    recording: {
      heading: "Record a visit",
      about:
        "The app asks for everyone’s permission before every recording. The recording stays on this computer in an encrypted folder.",
      open: "Record a visit…",
      openAnother: "Record another visit…",
      title: "Before you record",
      notice:
        "The microphone is off. It turns on after you select “Start recording” and stays on until you stop.",
      passphraseHeading: "1. Choose a passphrase",
      lossWarning:
        "You need this passphrase to open the recording. The app does not store it and cannot reset it.",
      askHeading: "2. Ask everyone",
      ask: "Ask each person out loud, including your clinician. Include anyone on the phone or on video.",
      suggestion: "You could say:",
      script:
        "“I’d like to record this visit to help me remember it. Is that okay with everyone?”",
      refusal: "If anyone says no, or you are not sure, choose “Do not record.”",
      acknowledgment: "I asked everyone, and each person said yes.",
      decline: "Do not record",
      start: "Start recording",
      declined: "You chose not to record. Nothing was recorded or saved.",
      startErrors: {
        alreadyRecording: "A recording is already running.",
        passphraseTooShort: "Use at least 12 characters for the passphrase.",
        notPending:
          "That prompt is no longer active, so no recording started. Open the prompt again.",
        notAcknowledged:
          "You did not confirm that everyone agreed, so no recording started. Open the prompt again when you are ready.",
        unavailable: "Something went wrong, so no recording started. Open the prompt again.",
      },
      phases: { starting: "Starting…", recording: "Recording", stopping: "Saving…" },
      phaseNotes: {
        starting:
          "The microphone may turn on now. Your computer may ask for permission.",
        recording:
          "The microphone is on. Closing or reloading this window ends the recording.",
        stopping: "The microphone is off. The app is saving the last few seconds.",
      },
      cancelStart: "Cancel",
      stop: "Stop recording",
      stopFailed:
        "The app could not confirm that the recording stopped. Quit the app to turn off the microphone.",
      level: "Microphone level",
      quiet: "No sound for a few seconds. Check that the microphone is not muted or covered.",
      possibleGaps: "The computer was briefly too busy. A moment of audio may be missing.",
      finishedTitle: "Recording saved",
      interruptedTitle: "The recording was interrupted",
      nothingRecordedTitle: "Nothing was recorded",
      interruptions: {
        permissionDenied:
          "The app does not have permission to use the microphone. You can allow it in your computer’s privacy settings.",
        noMicrophone:
          "The app could not use a microphone. Check that one is connected and selected as the sound input.",
        deviceLost: "The microphone was disconnected or its settings changed.",
        inputGap:
          "The microphone stopped sending audio. This happens when the computer sleeps. Anything said after that was not recorded.",
        overloaded: "The computer could not save audio fast enough.",
        storage:
          "The app could not save to the visits folder. Check your free disk space and folder permissions.",
        appClosed: "The app was closed.",
        reloaded: "The window was reloaded.",
        nothingRecorded: "You stopped before any audio was saved.",
        unexpected:
          "Something went wrong. Audio saved before that may still be in the visits folder.",
      },
      askAgain:
        "Recording does not restart by itself. To record again, ask everyone again first.",
      saved: (length) => `${length} of audio is saved and encrypted with your passphrase.`,
      consentRecord: (time, promptVersion) =>
        `You confirmed everyone’s permission on ${time}. Prompt version: ${promptVersion}.`,
      folder: "Folder:",
      noPlayback:
        "The app cannot play or delete recordings yet. The README explains how to open and remove these files.",
    },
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
      "Las personas, la enfermedad y el medicamento de esta consulta son inventados. No es una de sus grabaciones.",
    date: "Fecha",
    clinician: "Profesional de salud",
    length: "Duración",
    transcript: "Transcripción",
    transcriptNote:
      "Los tiempos indican cuándo habló cada persona. Este ejemplo no tiene audio.",
    speakers: { clinician: "Profesional de salud", patient: "Paciente" },
    showingBundled: "Está viendo el ejemplo que viene con la aplicación.",
    showingCopy: "Está viendo la copia cifrada que volvió a abrir.",
    recording: {
      heading: "Grabar una consulta",
      about:
        "La aplicación pide el permiso de todos antes de cada grabación. La grabación se queda en esta computadora, en una carpeta cifrada.",
      open: "Grabar una consulta…",
      openAnother: "Grabar otra consulta…",
      title: "Antes de grabar",
      notice:
        "El micrófono está apagado. Se enciende cuando usted elige «Iniciar grabación» y sigue encendido hasta que la detenga.",
      passphraseHeading: "1. Elija una frase de contraseña",
      lossWarning:
        "Necesita esta frase de contraseña para abrir la grabación. La aplicación no la guarda ni puede restablecerla.",
      askHeading: "2. Pregunte a todos",
      ask: "Pregunte en voz alta a cada persona, incluido su profesional de salud. Incluya a quienes participen por teléfono o por video.",
      suggestion: "Puede decir:",
      script:
        "«Me gustaría grabar esta consulta para recordarla mejor. ¿Están todos de acuerdo?»",
      refusal: "Si alguien dice que no, o si tiene dudas, elija «No grabar».",
      acknowledgment: "Pregunté a todos y cada persona dijo que sí.",
      decline: "No grabar",
      start: "Iniciar grabación",
      declined: "Eligió no grabar. No se grabó ni se guardó nada.",
      startErrors: {
        alreadyRecording: "Ya hay una grabación en curso.",
        passphraseTooShort: "Use al menos 12 caracteres en la frase de contraseña.",
        notPending:
          "Esa solicitud ya no está activa, así que no se inició ninguna grabación. Abra la solicitud de nuevo.",
        notAcknowledged:
          "No confirmó que todos aceptaron, así que no se inició ninguna grabación. Abra la solicitud de nuevo cuando quiera.",
        unavailable:
          "Algo salió mal, así que no se inició ninguna grabación. Abra la solicitud de nuevo.",
      },
      phases: { starting: "Iniciando…", recording: "Grabando", stopping: "Guardando…" },
      phaseNotes: {
        starting:
          "El micrófono puede activarse ahora. Es posible que su computadora le pida permiso.",
        recording:
          "El micrófono está encendido. Si cierra o recarga esta ventana, la grabación termina.",
        stopping:
          "El micrófono está apagado. La aplicación está guardando los últimos segundos.",
      },
      cancelStart: "Cancelar",
      stop: "Detener grabación",
      stopFailed:
        "La aplicación no pudo confirmar que la grabación se detuvo. Cierre la aplicación para apagar el micrófono.",
      level: "Nivel del micrófono",
      quiet:
        "No se oye nada desde hace unos segundos. Revise que el micrófono no esté silenciado ni tapado.",
      possibleGaps:
        "La computadora estuvo demasiado ocupada por un momento. Puede faltar un instante de audio.",
      finishedTitle: "Grabación guardada",
      interruptedTitle: "La grabación se interrumpió",
      nothingRecordedTitle: "No se grabó nada",
      interruptions: {
        permissionDenied:
          "La aplicación no tiene permiso para usar el micrófono. Puede permitirlo en los ajustes de privacidad de su computadora.",
        noMicrophone:
          "La aplicación no pudo usar un micrófono. Revise que haya uno conectado y elegido como entrada de sonido.",
        deviceLost: "El micrófono se desconectó o cambió su configuración.",
        inputGap:
          "El micrófono dejó de enviar audio. Esto ocurre cuando la computadora entra en reposo. Lo que se dijo después no se grabó.",
        overloaded: "La computadora no pudo guardar el audio con suficiente rapidez.",
        storage:
          "La aplicación no pudo guardar en la carpeta de consultas. Revise el espacio libre y los permisos de la carpeta.",
        appClosed: "La aplicación se cerró.",
        reloaded: "La ventana se recargó.",
        nothingRecorded: "La detuvo antes de que se guardara audio.",
        unexpected:
          "Algo salió mal. El audio guardado antes puede seguir en la carpeta de consultas.",
      },
      askAgain:
        "La grabación no se reanuda sola. Para grabar otra vez, primero pregunte de nuevo a todos.",
      saved: (length) =>
        `Se guardaron ${length} de audio, cifrados con su frase de contraseña.`,
      consentRecord: (time, promptVersion) =>
        `Confirmó el permiso de todos el ${time}. Versión de la solicitud: ${promptVersion}.`,
      folder: "Carpeta:",
      noPlayback:
        "La aplicación todavía no puede reproducir ni eliminar grabaciones. El archivo README explica cómo abrir y quitar estos archivos.",
    },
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
