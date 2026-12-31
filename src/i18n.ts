import type { KeyError, KeyState, LibraryError, VisitEnding } from "./library";
import type { ModelError } from "./model";
import type { ActiveStatus, Interruption, StartError } from "./recording";
import type { CopyError } from "./sample-copy";
import type { SpokenLanguage, TranscriptionError } from "./transcription";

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
  /** Shown while the library is not ready for a new recording. */
  blocked: string;
  open: string;
  openAnother: string;
  title: string;
  notice: string;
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
  indicatorFailed: string;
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
  inLibrary: string;
};

export type LibraryMessage =
  | { kind: "error"; key: LibraryError }
  | { kind: "success"; key: "closed" | "deleted" };

export type KeyTask = "starting" | "creating" | "unlocking" | "locking" | "resetting";

export type KeyMessage =
  | { kind: "error"; key: KeyError | "mismatch" | "setupNotConfirmed" }
  | {
      kind: "success";
      key: "created" | "setupCanceled" | "unlocked" | "locked" | "lockedItself" | "reset";
    };

type KeyMessages = {
  setupTitle: string;
  setupAbout: string;
  showCode: string;
  codeTitle: string;
  codeAbout: string;
  lossWarning: string;
  code: string;
  codeHint: string;
  written: string;
  cancelSetup: string;
  checkTitle: string;
  finish: string;
  showAgain: string;
  unlockTitle: string;
  passphrase: string;
  unlock: string;
  forgot: string;
  unlockedAbout: string;
  lock: string;
  resetTitle: string;
  resetAbout: string;
  reset: string;
  cancel: string;
  /** What is wrong with the key files and what the patient can do. */
  states: Record<Exclude<KeyState, "none" | "ready">, string>;
  tasks: Record<KeyTask, string>;
  errors: Record<Extract<KeyMessage, { kind: "error" }>["key"], string>;
  successes: Record<Extract<KeyMessage, { kind: "success" }>["key"], string>;
};

type LibraryMessages = {
  heading: string;
  estimates: string;
  empty: string;
  refresh: string;
  skipped: (count: number) => string;
  unknownDate: string;
  startedAbout: (time: string) => string;
  upTo: (length: string) => string;
  noAudioFiles: string;
  noEndFile: string;
  ownPassphrase: string;
  unknownKey: string;
  open: string;
  choose: string;
  passphrase: string;
  unlock: string;
  cancel: string;
  opening: string;
  endings: Record<VisitEnding["kind"], string>;
  missingParts: (count: number) => string;
  mismatched: string;
  notPlayable: string;
  play: string;
  pause: string;
  back: string;
  forward: string;
  position: string;
  jumpTime: string;
  go: string;
  invalidTime: (length: string) => string;
  positionOf: (position: string, length: string) => string;
  outputLost: string;
  unreadablePart: (from: string, until: string) => string;
  skipTo: (time: string) => string;
  close: string;
  delete: string;
  deleteTitle: string;
  deleteWarning: (time: string, length: string) => string;
  deleteLocked: string;
  deleteLockedTitle: string;
  /** Both values are only estimates. */
  deleteLockedWarning: (about: string, length: string) => string;
  keep: string;
  confirmDelete: string;
  deleting: string;
  errors: Record<LibraryError, string>;
  successes: Record<Extract<LibraryMessage, { kind: "success" }>["key"], string>;
};

export type ModelTask = "importing" | "verifying";

export type ModelMessage =
  | { kind: "error"; key: ModelError }
  | { kind: "success"; key: "imported" | "verified" };

type ModelMessages = {
  heading: string;
  about: string;
  missing: string;
  present: string;
  import: string;
  replace: string;
  verify: string;
  cancel: string;
  lookAgain: string;
  tasks: Record<ModelTask, string>;
  errors: Record<ModelError, string>;
  successes: Record<Extract<ModelMessage, { kind: "success" }>["key"], string>;
};

type TranscriptionMessages = {
  heading: string;
  about: string;
  /** For a recording that has its own passphrase. */
  stopsOnClose: string;
  spoken: string;
  wrongLanguage: string;
  languages: Record<SpokenLanguage, string>;
  start: string;
  again: string;
  cancel: string;
  loading: string;
  transcribing: string;
  canceling: string;
  progress: string;
  done: string;
  noSpeech: string;
  opening: string;
  unreadable: string;
  /** Shown while a new transcript is being made, and if that fails. */
  earlier: string;
  chosenLanguage: (language: string) => string;
  /** The wording in AGENTS.md. It needs outside review before release. */
  warning: string;
  gap: (from: string, until: string) => string;
  playHint: string;
  playLine: (time: string) => string;
  errors: Record<TranscriptionError, string>;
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
  key: KeyMessages;
  library: LibraryMessages;
  transcription: TranscriptionMessages;
  model: ModelMessages;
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
      blocked: "Before you can record, finish the step under “Your recordings” below.",
      open: "Record a visit…",
      openAnother: "Record another visit…",
      title: "Before you record",
      notice:
        "The microphone is off. It turns on after you select “Start recording” and stays on until you stop.",
      askHeading: "Ask everyone",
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
        libraryNotReady:
          "Your library is not ready, so no recording started. Look under “Your recordings” below.",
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
      indicatorFailed:
        "The app could not show its icon in the menu bar or system tray. Return to this window to stop recording.",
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
      saved: (length) => `${length} of audio is saved and encrypted.`,
      consentRecord: (time, promptVersion) =>
        `You confirmed everyone’s permission on ${time}. Prompt version: ${promptVersion}.`,
      folder: "Folder:",
      inLibrary: "You can play or delete it under “Your recordings” below.",
    },
    key: {
      setupTitle: "Set up your library",
      setupAbout:
        "Choose one passphrase to open all your new recordings. You do not need it to start a recording.",
      showCode: "Continue",
      codeTitle: "Write down your recovery code",
      codeAbout:
        "If you forget your passphrase, this code lets you choose a new one. Write it on paper and keep it somewhere safe. The app shows it only during setup and does not store it.",
      lossWarning:
        "If you lose both your passphrase and this code, nobody can open your recordings, ever.",
      code: "Recovery code",
      codeHint: "You can leave out hyphens and use lowercase letters.",
      written: "I wrote it down",
      cancelSetup: "Cancel setup",
      checkTitle: "Type the code from your paper",
      finish: "Finish setup",
      showAgain: "Show the code again",
      unlockTitle: "Unlock your library",
      passphrase: "Library passphrase",
      unlock: "Unlock library",
      forgot: "I forgot my passphrase…",
      unlockedAbout:
        "Your library is unlocked. It locks itself after 5 minutes unless you play a recording or use its playback controls. If you lock it yourself, transcription stops.",
      lock: "Lock library",
      resetTitle: "Choose a new passphrase",
      resetAbout:
        "Use your recovery code. Your recordings do not change, and the code keeps working.",
      reset: "Save new passphrase",
      cancel: "Cancel",
      states: {
        visitsNeedKey:
          "Some recordings need library key files that are missing, or the app cannot tell what they need. To protect them, the app will not create a new library. Copy every file whose name starts with “library-” from your backup to the “Patient Side Scribe” folder. If you do not need those recordings, delete them below.",
        repairable:
          "A library key file is missing. Use your recovery code to replace it, or copy every file whose name starts with “library-” from your backup to the “Patient Side Scribe” folder.",
        readOnly:
          "The recovery file is missing. You can open your recordings, but you cannot make new ones. Copy the file whose name ends with “-recovery.age” from your backup to the “Patient Side Scribe” folder.",
        incomplete:
          "Library key files are missing. Copy every file whose name starts with “library-” from your backup to the “Patient Side Scribe” folder.",
        mismatched:
          "The library key files are damaged or do not belong together. Nothing was changed. The README explains how to fix this.",
      },
      tasks: {
        starting: "Creating your recovery code…",
        creating: "Creating your library…",
        unlocking: "Checking the passphrase…",
        locking: "Locking the library…",
        resetting: "Checking the code and saving the new passphrase…",
      },
      errors: {
        mismatch: "The passphrases do not match. Type both again.",
        setupNotConfirmed:
          "Your computer could not confirm that the library was saved. Before you record, unlock it with your new passphrase to check.",
        recording: "The library stays locked while the app records.",
        busy: "The app is still checking another passphrase or code. Try again in a moment.",
        locked: "The library was locked before the check ended. Try again.",
        passphraseTooShort: "Use at least 12 characters. Type both passphrases again.",
        wrongCode: "That is not the code the app showed. Check your paper and try again.",
        noSetup: "The setup ended, so that code does not work. Start again to get a new one.",
        notSetUp: "The library key files are no longer there.",
        alreadySetUp: "A library already exists. It was not changed.",
        visitsNeedKey: "Some recordings need an earlier library, so no new one was created.",
        cannotUnlock:
          "The library did not unlock. Check what you typed and try again. If you are sure it is right, a key file may be damaged.",
        unreadable:
          "A library key file is damaged. Nothing was changed. The README explains how to fix this.",
        incomplete: "A library key file is missing. Nothing was changed.",
        mismatched:
          "The library key files do not belong together. Do not record until you fix this. The README explains how.",
        inUse: "Another window of this app is using the library. Try again in a moment.",
        unsafeLocation:
          "The app found a link or an unexpected item where the library belongs, so it changed nothing. Check the “Patient Side Scribe” folder in your home folder.",
        notConfirmed:
          "Your computer could not confirm that the new passphrase was saved. Try the new one first. If it does not work, use the old one.",
        storage:
          "The app could not read or save the library key files. Check the free disk space and folder permissions, then try again.",
      },
      successes: {
        created: "Your library is ready. You can record now.",
        setupCanceled: "Setup canceled. That code does not work anymore.",
        unlocked: "Library unlocked.",
        locked: "Library locked.",
        lockedItself: "The library locked itself.",
        reset: "New passphrase saved. Use it to unlock your library.",
      },
    },
    library: {
      heading: "Your recordings",
      estimates:
        "While a recording is closed, its date and length are estimates from file dates and names. They can be wrong.",
      empty: "There are no recordings in the visits folder.",
      refresh: "Refresh list",
      skipped: (count) =>
        count === 1
          ? "1 item in the visits folder is a link or cannot be read, so it is not listed."
          : `${count} items in the visits folder are links or cannot be read, so they are not listed.`,
      unknownDate: "Unknown date",
      startedAbout: (time) => `About ${time}`,
      upTo: (length) => `Up to ${length} of audio`,
      noAudioFiles: "No audio files found",
      noEndFile: "The file that marks the end is missing. The recording may be incomplete.",
      ownPassphrase: "This older recording has its own passphrase.",
      unknownKey:
        "The app cannot open this recording. Its key file is missing, damaged, or from a newer version of the app.",
      open: "Open",
      choose: "Unlock…",
      passphrase: "Passphrase for this recording",
      unlock: "Unlock",
      cancel: "Cancel",
      opening: "Opening the recording…",
      endings: {
        stopped: "You stopped this recording.",
        interrupted: "This recording was interrupted.",
        noRecord:
          "This recording is incomplete. It has no end record, which can happen if the app crashes. The last few seconds may be missing.",
        unreadableRecord:
          "The end record is damaged, so the app cannot tell how this recording ended.",
      },
      missingParts: (count) =>
        count === 1
          ? "1 part of the audio is missing. Playback stops there and tells you."
          : `${count} parts of the audio are missing. Playback stops at each one and tells you.`,
      mismatched:
        "The audio does not match the length in the end record. Some audio may be missing or extra.",
      notPlayable: "This recording has no audio that the app can read.",
      play: "Play",
      pause: "Pause",
      back: "Back 10 seconds",
      forward: "Forward 10 seconds",
      position: "Position",
      jumpTime: "Time (m:ss or h:mm:ss)",
      go: "Go",
      invalidTime: (length) => `Enter a time from 0:00 to ${length} using m:ss or h:mm:ss.`,
      positionOf: (position, length) => `${position} of ${length}`,
      outputLost:
        "Playback stopped because the sound output changed or is not available. Check it, then select “Play.”",
      unreadablePart: (from, until) =>
        `Playback stopped. The audio from ${from} to ${until} is missing or damaged.`,
      skipTo: (time) => `Skip to ${time} and play`,
      close: "Close recording",
      delete: "Delete recording…",
      deleteTitle: "Delete this recording?",
      deleteWarning: (time, length) =>
        `This deletes the recording from ${time} (${length}) and its transcript. You cannot undo this. Backups and copies made by other software are not deleted.`,
      deleteLocked: "Delete without opening…",
      deleteLockedTitle: "Delete without opening?",
      deleteLockedWarning: (about, length) =>
        `${about}. ${length}. The app has not opened this recording, so make sure it is the right one. This also deletes its transcript. You cannot undo this. Backups and copies made by other software are not deleted.`,
      keep: "Keep recording",
      confirmDelete: "Delete recording",
      deleting: "Deleting the recording…",
      errors: {
        recording: "Recordings stay closed while the app records.",
        busy: "The app is still checking another passphrase. Try again in a moment.",
        locked: "The recording was locked. Unlock it to open it again.",
        cannotUnlock:
          "The recording did not unlock. Check the passphrase and try again. If you are sure it is right, the key file may be damaged.",
        otherLibrary:
          "The recording did not open. It belongs to another library, or its key file is damaged. Nothing was changed.",
        unreadable:
          "The recording is damaged, incomplete, or from another version of the app. Nothing was changed.",
        notFound: "The recording is no longer in the visits folder. Refresh the list.",
        inUse:
          "This recording is in use. Cancel its transcription, or close the other window of this app that has it open.",
        unsafeLocation:
          "The app found a link or an unexpected item where the recording belongs, so it changed nothing. Check the “Patient Side Scribe” folder in your home folder.",
        unexpectedItems:
          "Nothing was deleted. The recording’s folder holds items that the app did not create. Move them somewhere else, then try again.",
        partlyDeleted:
          "The app could not delete everything. Check the folder permissions, then try again.",
        storage:
          "The app could not read the visits folder. Check the folder permissions, then try again.",
      },
      successes: {
        closed: "Recording closed.",
        deleted: "Recording deleted.",
      },
    },
    transcription: {
      heading: "Transcript of this recording",
      about:
        "The app encrypts the transcript and saves it with this recording. Transcription continues if the library locks itself. It stops if you lock the library, start recording, or quit the app.",
      stopsOnClose: "It also stops if you close this older recording.",
      spoken: "Language spoken in the visit",
      wrongLanguage: "If you choose the wrong language, the text can come out translated.",
      languages: { auto: "Detect English or Spanish", en: "English", es: "Spanish" },
      start: "Transcribe",
      again: "Transcribe again",
      cancel: "Cancel transcription",
      loading: "Checking and loading the model…",
      transcribing: "Transcribing. This can take a while.",
      canceling: "Canceling…",
      progress: "Progress",
      done: "Transcript saved.",
      noSpeech: "The model found no speech in this recording.",
      opening: "Opening the saved transcript…",
      unreadable:
        "The app cannot read the saved transcript. It may be damaged or from another version of the app. You can still play or delete the recording. If you transcribe again, the new transcript replaces it.",
      earlier: "This is the saved transcript. A new one replaces it only when it is ready.",
      chosenLanguage: (language) => `Language chosen for this transcript: ${language}`,
      warning:
        "This transcript was created by a local AI model. It can miss words, get them wrong, or include words nobody said. Play the recording to check anything important, such as medicines, doses, and instructions.",
      gap: (from, until) =>
        `The audio from ${from} to ${until} is missing or damaged, so it has no transcript.`,
      playHint: "Select a line to play the recording from there.",
      playLine: (time) => `Play ${time}`,
      errors: {
        locked: "The recording was locked, so transcription stopped.",
        noAudio: "This recording has no audio that the app can read.",
        outOfMemory: "There is not enough free memory. Close other apps, then try again.",
        failed: "Transcription failed. The recording was not changed. Try again.",
        notSaved:
          "The app could not confirm that the transcript was saved. The recording was not changed. Check the free disk space and folder permissions, then try again.",
        recording:
          "Recording comes first, so transcription stopped. Try again after you finish recording.",
        busy: "The app is still using the model. Try again in a moment.",
        canceled: "Transcription canceled. The recording was not changed.",
        notInstalled: "Import the model under “Transcription model” first.",
        changed:
          "The saved model is damaged or was changed. Replace it under “Transcription model,” then try again.",
        unsafeLocation:
          "The app found a link or an unexpected item where the model belongs. The README explains where to look.",
        storage:
          "The app could not read its copy of the model. Check the folder permissions, then try again.",
      },
    },
    model: {
      heading: "Transcription model",
      about:
        "The app needs this model to transcribe. Download ggml-large-v3-turbo.bin (1.6 GB), then import it here. The README links to the file. The app keeps its own copy.",
      missing: "No model has been added.",
      present: "A model file is saved. Check it to make sure it is complete and unchanged.",
      import: "Import model…",
      replace: "Replace model…",
      verify: "Check model",
      cancel: "Cancel",
      lookAgain: "Try again",
      tasks: {
        importing: "Importing and checking the model. This can take a few minutes.",
        verifying: "Checking the model…",
      },
      errors: {
        recording:
          "Recording comes first, so work on the model stopped. Try again after you finish recording.",
        busy: "The app is still working on the model. Try again in a moment.",
        canceled: "Canceled. Nothing was changed.",
        pickerFailed: "The app could not open the file picker. Try again.",
        notAFile: "Choose the model file itself, not a folder or a link. Nothing was changed.",
        sourceUnreadable:
          "The app could not read that file. Check that it is still there and that you can open it. Nothing was changed.",
        incomplete:
          "That file is incomplete. Download it again, then import the new file. Nothing was changed.",
        wrongFile:
          "That is not the right file, or it is damaged. Choose ggml-large-v3-turbo.bin. Nothing was changed.",
        notInstalled: "The model file is no longer there. Import it again.",
        changed: "The saved model is damaged or was changed. Replace it before you use it.",
        diskFull: "There is not enough free disk space. Free up at least 2 GB, then try again.",
        unsafeLocation:
          "The app found a link or an unexpected item where the model belongs, so it changed nothing. The README explains where to look.",
        storage:
          "The app could not read or save its copy of the model. Check the folder permissions, then try again.",
      },
      successes: {
        imported: "Model imported. It is complete and unchanged.",
        verified: "The model is complete and unchanged.",
      },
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
      blocked: "Para poder grabar, primero complete el paso en «Sus grabaciones», más abajo.",
      open: "Grabar una consulta…",
      openAnother: "Grabar otra consulta…",
      title: "Antes de grabar",
      notice:
        "El micrófono está apagado. Se enciende cuando usted elige «Iniciar grabación» y sigue encendido hasta que la detenga.",
      askHeading: "Pregunte a todos",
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
        libraryNotReady:
          "La biblioteca no está lista, así que no se inició ninguna grabación. Revise «Sus grabaciones», más abajo.",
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
      indicatorFailed:
        "La aplicación no pudo mostrar su icono en la barra de menús ni en la bandeja del sistema. Vuelva a esta ventana para detener la grabación.",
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
      saved: (length) => `Se guardaron ${length} de audio cifrado.`,
      consentRecord: (time, promptVersion) =>
        `Confirmó el permiso de todos el ${time}. Versión de la solicitud: ${promptVersion}.`,
      folder: "Carpeta:",
      inLibrary: "Puede reproducirla o eliminarla más abajo, en «Sus grabaciones».",
    },
    key: {
      setupTitle: "Configure su biblioteca",
      setupAbout:
        "Elija una sola frase de contraseña para abrir todas sus grabaciones nuevas. Para empezar a grabar no la necesita.",
      showCode: "Continuar",
      codeTitle: "Anote su código de recuperación",
      codeAbout:
        "Si olvida su frase de contraseña, con este código puede elegir otra. Anótelo en papel y guárdelo en un lugar seguro. La aplicación solo lo muestra durante la configuración y no lo guarda.",
      lossWarning:
        "Si pierde la frase de contraseña y también este código, nadie podrá abrir sus grabaciones nunca más.",
      code: "Código de recuperación",
      codeHint: "Puede omitir los guiones y usar minúsculas.",
      written: "Ya lo anoté",
      cancelSetup: "Cancelar configuración",
      checkTitle: "Escriba el código que anotó",
      finish: "Terminar configuración",
      showAgain: "Mostrar el código otra vez",
      unlockTitle: "Desbloquee su biblioteca",
      passphrase: "Frase de contraseña de la biblioteca",
      unlock: "Desbloquear biblioteca",
      forgot: "Olvidé mi frase de contraseña…",
      unlockedAbout:
        "Su biblioteca está desbloqueada. Si en 5 minutos no reproduce una grabación ni usa los controles de reproducción, se bloquea sola. Si usted la bloquea, la transcripción se detiene.",
      lock: "Bloquear biblioteca",
      resetTitle: "Elija una nueva frase de contraseña",
      resetAbout:
        "Use su código de recuperación. Sus grabaciones no cambian y el código sigue sirviendo.",
      reset: "Guardar nueva frase",
      cancel: "Cancelar",
      states: {
        visitsNeedKey:
          "Algunas grabaciones necesitan archivos de clave que faltan, o no se puede saber qué necesitan. Para protegerlas, la aplicación no creará otra biblioteca. Copie de su copia de seguridad todos los archivos que empiezan con «library-» a la carpeta «Patient Side Scribe». Si no necesita esas grabaciones, elimínelas más abajo.",
        repairable:
          "Falta un archivo de clave de la biblioteca. Para reemplazarlo, use su código de recuperación. También puede copiar de su copia de seguridad todos los archivos que empiezan con «library-» a la carpeta «Patient Side Scribe».",
        readOnly:
          "Falta el archivo de recuperación. Puede abrir sus grabaciones, pero no hacer nuevas. Copie de su copia de seguridad el archivo que termina en «-recovery.age» a la carpeta «Patient Side Scribe».",
        incomplete:
          "Faltan archivos de clave de la biblioteca. Copie de su copia de seguridad todos los archivos que empiezan con «library-» a la carpeta «Patient Side Scribe».",
        mismatched:
          "Los archivos de clave de la biblioteca están dañados o no corresponden entre sí. No se modificó nada. El archivo README explica cómo resolverlo.",
      },
      tasks: {
        starting: "Creando su código de recuperación…",
        creating: "Creando su biblioteca…",
        unlocking: "Comprobando la frase de contraseña…",
        locking: "Bloqueando la biblioteca…",
        resetting: "Comprobando el código y guardando la nueva frase de contraseña…",
      },
      errors: {
        mismatch: "Las frases de contraseña no coinciden. Escriba ambas de nuevo.",
        setupNotConfirmed:
          "La computadora no pudo confirmar que se guardó la biblioteca. Antes de grabar, desbloquéela con su nueva frase de contraseña para comprobarlo.",
        recording: "Mientras la aplicación graba, la biblioteca permanece bloqueada.",
        busy: "La aplicación todavía está comprobando otra frase de contraseña o código. Inténtelo de nuevo en un momento.",
        locked: "La biblioteca se bloqueó antes de terminar la comprobación. Inténtelo de nuevo.",
        passphraseTooShort:
          "Use al menos 12 caracteres. Escriba ambas frases de contraseña de nuevo.",
        wrongCode:
          "No es el código que mostró la aplicación. Revise lo que anotó e inténtelo de nuevo.",
        noSetup:
          "La configuración terminó, así que ese código no sirve. Empiece de nuevo para obtener otro.",
        notSetUp: "Los archivos de clave de la biblioteca ya no están.",
        alreadySetUp: "Ya existe una biblioteca. No se modificó.",
        visitsNeedKey:
          "Algunas grabaciones necesitan una biblioteca anterior, así que no se creó otra.",
        cannotUnlock:
          "La biblioteca no se desbloqueó. Revise lo que escribió e inténtelo de nuevo. Si es correcto, es posible que un archivo de clave esté dañado.",
        unreadable:
          "Un archivo de clave de la biblioteca está dañado. No se modificó nada. El archivo README explica cómo resolverlo.",
        incomplete: "Falta un archivo de clave de la biblioteca. No se modificó nada.",
        mismatched:
          "Los archivos de clave de la biblioteca no corresponden entre sí. No grabe hasta resolverlo. El archivo README explica cómo.",
        inUse:
          "Otra ventana de la aplicación está usando la biblioteca. Inténtelo de nuevo en un momento.",
        unsafeLocation:
          "Hay un enlace o un elemento inesperado en el lugar de la biblioteca, así que no se modificó nada. Revise la carpeta «Patient Side Scribe» de su carpeta de inicio.",
        notConfirmed:
          "La computadora no pudo confirmar que se guardó la nueva frase de contraseña. Pruebe primero la nueva. Si no funciona, use la anterior.",
        storage:
          "No se pudieron leer o guardar los archivos de clave de la biblioteca. Revise el espacio libre y los permisos de la carpeta e inténtelo de nuevo.",
      },
      successes: {
        created: "Su biblioteca está lista. Ya puede grabar.",
        setupCanceled: "Configuración cancelada. Ese código ya no sirve.",
        unlocked: "Biblioteca desbloqueada.",
        locked: "Biblioteca bloqueada.",
        lockedItself: "La biblioteca se bloqueó sola.",
        reset: "Nueva frase de contraseña guardada. Úsela para desbloquear su biblioteca.",
      },
    },
    library: {
      heading: "Sus grabaciones",
      estimates:
        "Mientras una grabación está cerrada, su fecha y duración son estimaciones según las fechas y los nombres de los archivos. Pueden ser incorrectas.",
      empty: "No hay grabaciones en la carpeta de consultas.",
      refresh: "Actualizar la lista",
      skipped: (count) =>
        count === 1
          ? "1 elemento de la carpeta de consultas es un enlace o no se puede leer, así que no aparece en la lista."
          : `${count} elementos de la carpeta de consultas son enlaces o no se pueden leer, así que no aparecen en la lista.`,
      unknownDate: "Fecha desconocida",
      startedAbout: (time) => `Aprox. ${time}`,
      upTo: (length) => `Hasta ${length} de audio`,
      noAudioFiles: "No se encontraron archivos de audio",
      noEndFile:
        "Falta el archivo que marca el final. Es posible que la grabación esté incompleta.",
      ownPassphrase: "Esta grabación anterior tiene su propia frase de contraseña.",
      unknownKey:
        "No se puede abrir esta grabación. El archivo de su clave falta, está dañado o es de una versión más nueva de la aplicación.",
      open: "Abrir",
      choose: "Desbloquear…",
      passphrase: "Frase de contraseña de esta grabación",
      unlock: "Desbloquear",
      cancel: "Cancelar",
      opening: "Abriendo la grabación…",
      endings: {
        stopped: "Usted detuvo esta grabación.",
        interrupted: "Esta grabación se interrumpió.",
        noRecord:
          "Esta grabación está incompleta. No tiene registro final, lo que puede ocurrir si la aplicación falla. Pueden faltar los últimos segundos.",
        unreadableRecord:
          "El registro final está dañado, así que la aplicación no puede saber cómo terminó esta grabación.",
      },
      missingParts: (count) =>
        count === 1
          ? "Falta 1 parte del audio. La reproducción se detiene ahí y le avisa."
          : `Faltan ${count} partes del audio. La reproducción se detiene en cada una y le avisa.`,
      mismatched:
        "El audio no coincide con la duración del registro final. Puede faltar o sobrar audio.",
      notPlayable: "Esta grabación no tiene audio que la aplicación pueda leer.",
      play: "Reproducir",
      pause: "Pausar",
      back: "Retroceder 10 segundos",
      forward: "Avanzar 10 segundos",
      position: "Posición",
      jumpTime: "Tiempo (m:ss o h:mm:ss)",
      go: "Ir",
      invalidTime: (length) => `Ingrese un tiempo entre 0:00 y ${length} en formato m:ss o h:mm:ss.`,
      positionOf: (position, length) => `${position} de ${length}`,
      outputLost:
        "La reproducción se detuvo porque la salida de sonido cambió o no está disponible. Revísela y elija «Reproducir».",
      unreadablePart: (from, until) =>
        `La reproducción se detuvo. El audio de ${from} a ${until} falta o está dañado.`,
      skipTo: (time) => `Saltar a ${time} y reproducir`,
      close: "Cerrar la grabación",
      delete: "Eliminar la grabación…",
      deleteTitle: "¿Eliminar esta grabación?",
      deleteWarning: (time, length) =>
        `Se eliminarán la grabación del ${time} (${length}) y su transcripción. No se puede deshacer. Las copias de seguridad y las copias hechas por otros programas no se eliminan.`,
      deleteLocked: "Eliminar sin abrir…",
      deleteLockedTitle: "¿Eliminar sin abrir?",
      deleteLockedWarning: (about, length) =>
        `${about}. ${length}. La aplicación no ha abierto esta grabación, así que revise que sea la correcta. También se elimina su transcripción. No se puede deshacer. Las copias de seguridad y las copias hechas por otros programas no se eliminan.`,
      keep: "Conservar la grabación",
      confirmDelete: "Eliminar la grabación",
      deleting: "Eliminando la grabación…",
      errors: {
        recording: "Mientras la aplicación graba, las grabaciones permanecen cerradas.",
        busy: "La aplicación todavía está comprobando otra frase de contraseña. Inténtelo de nuevo en un momento.",
        locked:
          "La grabación se bloqueó. Para abrirla otra vez, desbloquéela.",
        cannotUnlock:
          "La grabación no se desbloqueó. Revise la frase de contraseña e inténtelo de nuevo. Si la frase es correcta, es posible que el archivo de la clave esté dañado.",
        otherLibrary:
          "La grabación no se abrió. Es de otra biblioteca o el archivo de su clave está dañado. No se modificó nada.",
        unreadable:
          "La grabación está dañada, está incompleta o es de otra versión de la aplicación. No se modificó nada.",
        notFound:
          "La grabación ya no está en la carpeta de consultas. Actualice la lista.",
        inUse:
          "La grabación está en uso. Cancele su transcripción o cierre la otra ventana de la aplicación que la tiene abierta.",
        unsafeLocation:
          "La aplicación encontró un enlace o un elemento inesperado en el lugar de la grabación y no modificó nada. Revise la carpeta «Patient Side Scribe» de su carpeta de inicio.",
        unexpectedItems:
          "No se eliminó nada. La carpeta de la grabación contiene elementos que la aplicación no creó. Muévalos a otro lugar e inténtelo de nuevo.",
        partlyDeleted:
          "La aplicación no pudo eliminar todo. Revise los permisos de la carpeta e inténtelo de nuevo.",
        storage:
          "La aplicación no pudo leer la carpeta de consultas. Revise los permisos de la carpeta e inténtelo de nuevo.",
      },
      successes: {
        closed: "Grabación cerrada.",
        deleted: "Grabación eliminada.",
      },
    },
    transcription: {
      heading: "Transcripción de la grabación",
      about:
        "La transcripción se guarda cifrada junto con la grabación. Si la biblioteca se bloquea sola, la transcripción continúa. Si usted bloquea la biblioteca, empieza a grabar o cierra la aplicación, se detiene.",
      stopsOnClose: "Si cierra esta grabación anterior, también se detiene.",
      spoken: "Idioma que se habló en la consulta",
      wrongLanguage: "Si elige el idioma equivocado, el texto puede salir traducido.",
      languages: { auto: "Detectar inglés o español", en: "Inglés", es: "Español" },
      start: "Transcribir",
      again: "Transcribir de nuevo",
      cancel: "Cancelar transcripción",
      loading: "Comprobando y cargando el modelo…",
      transcribing: "Transcribiendo. Puede tardar.",
      canceling: "Cancelando…",
      progress: "Avance",
      done: "Transcripción guardada.",
      noSpeech: "El modelo no encontró voz en la grabación.",
      opening: "Abriendo la transcripción guardada…",
      unreadable:
        "No se puede leer la transcripción guardada. Puede estar dañada o ser de otra versión de la aplicación. Todavía puede reproducir o eliminar la grabación. Si transcribe de nuevo, la nueva transcripción la reemplaza.",
      earlier: "Esta es la transcripción guardada. Cuando la nueva esté lista, la reemplaza.",
      chosenLanguage: (language) => `Idioma elegido para esta transcripción: ${language}`,
      warning:
        "Un modelo de IA local creó esta transcripción. Puede omitir palabras, equivocarse o incluir palabras que nadie dijo. Escuche la grabación para comprobar todo lo importante, como medicinas, dosis e indicaciones.",
      gap: (from, until) =>
        `El audio de ${from} a ${until} falta o está dañado, así que no tiene transcripción.`,
      playHint: "Elija una línea para reproducir la grabación desde ahí.",
      playLine: (time) => `Reproducir ${time}`,
      errors: {
        locked: "La grabación se bloqueó, así que se detuvo la transcripción.",
        noAudio: "La grabación no tiene audio que la aplicación pueda leer.",
        outOfMemory:
          "No hay suficiente memoria libre. Cierre otras aplicaciones e inténtelo de nuevo.",
        failed: "La transcripción falló. La grabación no cambió. Inténtelo de nuevo.",
        notSaved:
          "No se pudo confirmar que se guardó la transcripción. La grabación no cambió. Revise el espacio libre y los permisos de la carpeta e inténtelo de nuevo.",
        recording:
          "La grabación tiene prioridad, así que se detuvo la transcripción. Cuando termine de grabar, inténtelo de nuevo.",
        busy: "La aplicación todavía está usando el modelo. Inténtelo de nuevo en un momento.",
        canceled: "Transcripción cancelada. La grabación no cambió.",
        notInstalled: "Primero importe el modelo en «Modelo de transcripción».",
        changed:
          "El modelo guardado está dañado o cambió. Reemplácelo en «Modelo de transcripción» e inténtelo de nuevo.",
        unsafeLocation:
          "Hay un enlace o un elemento inesperado en el lugar del modelo. El archivo README explica dónde buscar.",
        storage:
          "No se pudo leer la copia del modelo. Revise los permisos de la carpeta e inténtelo de nuevo.",
      },
    },
    model: {
      heading: "Modelo de transcripción",
      about:
        "Para transcribir, la aplicación necesita este modelo. Descargue ggml-large-v3-turbo.bin (1.6 GB) e impórtelo aquí. El enlace está en el archivo README. La aplicación guarda su propia copia.",
      missing: "No hay ningún modelo.",
      present: "Hay un modelo guardado. Compruebe que esté completo y sin cambios.",
      import: "Importar modelo…",
      replace: "Reemplazar modelo…",
      verify: "Comprobar modelo",
      cancel: "Cancelar",
      lookAgain: "Intentar de nuevo",
      tasks: {
        importing: "Importando y comprobando el modelo. Puede tardar unos minutos.",
        verifying: "Comprobando el modelo…",
      },
      errors: {
        recording:
          "La grabación tiene prioridad, así que se detuvo el trabajo con el modelo. Cuando termine de grabar, inténtelo de nuevo.",
        busy: "La aplicación todavía está trabajando con el modelo. Inténtelo de nuevo en un momento.",
        canceled: "Cancelado. No se modificó nada.",
        pickerFailed: "No se pudo abrir la ventana para elegir el archivo. Inténtelo de nuevo.",
        notAFile: "Elija el archivo del modelo, no una carpeta ni un enlace. No se modificó nada.",
        sourceUnreadable:
          "No se pudo leer el archivo. Revise que siga ahí y que pueda abrirlo. No se modificó nada.",
        incomplete:
          "El archivo está incompleto. Descárguelo otra vez e importe el nuevo. No se modificó nada.",
        wrongFile:
          "No es el archivo correcto o está dañado. Elija ggml-large-v3-turbo.bin. No se modificó nada.",
        notInstalled: "El modelo ya no está en la computadora. Impórtelo de nuevo.",
        changed: "El modelo guardado está dañado o cambió. Antes de usarlo, reemplácelo.",
        diskFull:
          "No hay suficiente espacio en el disco. Libere al menos 2 GB e inténtelo de nuevo.",
        unsafeLocation:
          "Hay un enlace o un elemento inesperado en el lugar del modelo, así que no se modificó nada. El archivo README explica dónde buscar.",
        storage:
          "No se pudo leer o guardar la copia del modelo. Revise los permisos de la carpeta e inténtelo de nuevo.",
      },
      successes: {
        imported: "Modelo importado. Está completo y sin cambios.",
        verified: "El modelo está completo y sin cambios.",
      },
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

export function formatTime(
  unixMs: number,
  language: Language,
  timeStyle: "short" | "medium" = "medium",
) {
  return new Intl.DateTimeFormat(language, { dateStyle: "long", timeStyle }).format(unixMs);
}
