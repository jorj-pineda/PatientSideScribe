import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { formatTime, type Language, messages } from "./i18n";
import { PassphraseField, takeSecrets } from "./PassphraseField";
import {
  type ActiveStatus,
  beginConsent,
  cancelConsent,
  type ConsentPrompt,
  type EndedStatus,
  isActive,
  microphoneName,
  type RecordingStatus,
  type SavedVisit,
  type StartError,
  startRecording,
  stopRecording,
  toStartError,
} from "./recording";
import { clockMs } from "./visit";

type PassphraseProblem = "mismatch" | "passphraseTooShort";

type Request =
  | { status: "none" }
  | { status: "opening" }
  | {
      status: "asking";
      prompt: ConsentPrompt;
      busy: boolean;
      problem: PassphraseProblem | null;
    }
  | { status: "declined" }
  | { status: "failed"; error: StartError };

export function RecordingPanel({
  language,
  recording,
  onStarted,
}: {
  language: Language;
  recording: RecordingStatus;
  onStarted: () => void;
}) {
  return isActive(recording) ? (
    <ActiveRecording language={language} recording={recording} />
  ) : (
    <NewRecording
      ended={recording.phase === "idle" ? null : recording}
      language={language}
      onStarted={onStarted}
    />
  );
}

function ActiveRecording({
  language,
  recording,
}: {
  language: Language;
  recording: ActiveStatus;
}) {
  const text = messages[language].recording;
  const [stopFailed, setStopFailed] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const { phase } = recording;
  const progress = phase === "starting" ? null : recording;

  // Not the stop button, because a held Enter key would press it.
  useEffect(() => heading.current?.focus(), []);

  async function stop() {
    setStopFailed(false);
    try {
      await stopRecording();
    } catch {
      setStopFailed(true);
    }
  }

  return (
    <section className={`card panel active ${phase}`}>
      <h1 ref={heading} tabIndex={-1}>
        <span className="light" aria-hidden="true" />
        {text.phases[phase]}
      </h1>
      <p role="timer" className="elapsed">
        {clockMs(progress?.elapsedMs ?? 0)}
      </p>
      <button
        type="button"
        className="stop"
        disabled={phase === "stopping"}
        onClick={() => void stop()}
      >
        {phase === "starting" ? text.cancelStart : text.stop}
      </button>
      <label className="level">
        <span>{text.level}</span>
        <meter
          min={0}
          max={1}
          value={phase === "recording" ? loudness(recording.level) : 0}
        />
      </label>
      <div role="status">
        <p>{text.phaseNotes[phase]}</p>
        {phase !== "stopping" && recording.indicatorFailed && (
          <p className="message error">{text.indicatorFailed}</p>
        )}
        {phase === "recording" && recording.maySleep && (
          <p className="message error">{text.maySleep}</p>
        )}
        {phase === "recording" && recording.quiet && (
          <p className="message error">{text.quiet}</p>
        )}
        {progress && progress.possibleGaps > 0 && (
          <p className="message error">{text.possibleGaps}</p>
        )}
        {stopFailed && <p className="message error">{text.stopFailed}</p>}
      </div>
    </section>
  );
}

function NewRecording({
  ended,
  language,
  onStarted,
}: {
  ended: EndedStatus | null;
  language: Language;
  onStarted: () => void;
}) {
  const text = messages[language].recording;
  const [request, setRequest] = useState<Request>({ status: "none" });
  const openButton = useRef<HTMLButtonElement>(null);
  const headingId = useId();

  async function open() {
    if (request.status === "opening") return;
    setRequest({ status: "opening" });
    try {
      const prompt = await beginConsent();
      setRequest({ status: "asking", prompt, busy: false, problem: null });
    } catch (error) {
      setRequest({ status: "failed", error: toStartError(error) });
    }
  }

  async function start(prompt: ConsentPrompt, acknowledged: boolean, passphrase: string) {
    setRequest({ status: "asking", prompt, busy: true, problem: null });
    let next: Request = { status: "none" };
    try {
      await startRecording(prompt, acknowledged, passphrase);
      onStarted();
    } catch (failure) {
      const error = toStartError(failure);
      if (error === "passphraseTooShort") {
        next = { status: "asking", prompt, busy: false, problem: error };
      } else {
        next = { status: "failed", error };
        // Retrying needs a new prompt, so this one must not stay valid.
        void cancelConsent(prompt).catch(() => {});
      }
    }
    // If the patient declined while this was running, that answer stands.
    setRequest((current) =>
      current.status === "asking" && current.prompt === prompt ? next : current,
    );
  }

  async function decline(prompt: ConsentPrompt, started: boolean) {
    setRequest({ status: "declined" });
    try {
      await cancelConsent(prompt);
      if (started) {
        await stopRecording();
      }
    } catch (error) {
      setRequest({ status: "failed", error: toStartError(error) });
    }
  }

  return (
    <section className="card panel" aria-labelledby={headingId}>
      <h2 id={headingId}>{text.heading}</h2>
      {ended && request.status === "none" && <Ended ended={ended} language={language} />}
      <p>{text.about}</p>
      <button
        ref={openButton}
        type="button"
        className="primary record"
        onClick={() => void open()}
      >
        {ended ? text.openAnother : text.open}
      </button>
      <div role="status">
        {request.status === "declined" && <p className="message">{text.declined}</p>}
        {request.status === "failed" && (
          <p className="message error">{text.startErrors[request.error]}</p>
        )}
      </div>

      {request.status === "asking" && (
        <ConsentDialog
          key={request.prompt.attemptId}
          busy={request.busy}
          language={language}
          problem={request.problem}
          onClosed={() => openButton.current?.focus()}
          onDecline={() => void decline(request.prompt, request.busy)}
          onProblem={(problem) => setRequest({ ...request, problem })}
          onStart={(acknowledged, passphrase) =>
            void start(request.prompt, acknowledged, passphrase)
          }
        />
      )}
    </section>
  );
}

function Ended({ ended, language }: { ended: EndedStatus; language: Language }) {
  const text = messages[language].recording;
  const heading = useRef<HTMLHeadingElement>(null);
  const interrupted = ended.phase === "interrupted";
  // After an unexpected failure, Rust cannot say whether audio was saved.
  const mayHaveAudio =
    ended.saved !== null || (interrupted && ended.reason === "unexpected");
  const title = !interrupted
    ? text.finishedTitle
    : mayHaveAudio
      ? text.interruptedTitle
      : text.nothingRecordedTitle;

  useEffect(() => heading.current?.focus(), []);

  return (
    <div className={`message ended ${interrupted ? "error" : ""}`}>
      <h3 ref={heading} tabIndex={-1}>
        {title}
      </h3>
      {interrupted && <p>{text.interruptions[ended.reason]}</p>}
      {ended.saved && <Saved language={language} saved={ended.saved} />}
      {interrupted && <p>{text.askAgain}</p>}
    </div>
  );
}

function Saved({ language, saved }: { language: Language; saved: SavedVisit }) {
  const text = messages[language].recording;
  return (
    <>
      <p>{text.saved(clockMs(saved.durationMs))}</p>
      {saved.possibleGaps > 0 && <p>{text.possibleGaps}</p>}
      <p>
        {text.consentRecord(
          formatTime(saved.confirmedAtUnixMs, language),
          saved.promptVersion,
        )}
      </p>
      <p>
        {text.folder} <code>{saved.folder}</code>
      </p>
      <p>{text.inLibrary}</p>
    </>
  );
}

/** Mounted once per attempt, so every answer starts empty. */
function ConsentDialog({
  busy,
  language,
  problem,
  onClosed,
  onDecline,
  onProblem,
  onStart,
}: {
  busy: boolean;
  language: Language;
  problem: PassphraseProblem | null;
  onClosed: () => void;
  onDecline: () => void;
  onProblem: (problem: PassphraseProblem) => void;
  onStart: (acknowledged: boolean, passphrase: string) => void;
}) {
  const text = messages[language].recording;
  const copyText = messages[language].copy;
  const [acknowledged, setAcknowledged] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const title = useRef<HTMLHeadingElement>(null);
  const titleId = useId();
  const noticeId = useId();

  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
    // Start at the top so a screen reader reads the instructions first.
    title.current?.focus();
    return onClosed;
  }, []);

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const [passphrase, repeated] = takeSecrets(form, ["passphrase", "repeated"]);
    form.querySelector<HTMLInputElement>("input[name=passphrase]")?.focus();
    if (passphrase === repeated) onStart(acknowledged, passphrase);
    else onProblem("mismatch");
  }

  return (
    <dialog
      ref={dialog}
      className="card"
      aria-labelledby={titleId}
      aria-describedby={noticeId}
      onCancel={onDecline}
    >
      <form onSubmit={submit}>
        <h2 ref={title} id={titleId} tabIndex={-1}>
          {text.title}
        </h2>
        <p id={noticeId} className="notice">
          {text.notice}
        </p>
        <MicrophoneName language={language} />

        <h3>{text.passphraseHeading}</h3>
        <p>
          <strong>{text.lossWarning}</strong>
        </p>
        <PassphraseField
          name="passphrase"
          label={copyText.newPassphrase}
          hint={copyText.passphraseHint}
          autoComplete="new-password"
        />
        <PassphraseField
          name="repeated"
          label={copyText.repeatPassphrase}
          autoComplete="new-password"
        />

        <h3>{text.askHeading}</h3>
        <p>{text.ask}</p>
        <div>
          <p>{text.suggestion}</p>
          <blockquote>{text.script}</blockquote>
        </div>
        <p>{text.refusal}</p>
        <label className="acknowledgment">
          <input
            type="checkbox"
            checked={acknowledged}
            disabled={busy}
            onChange={(event) => setAcknowledged(event.target.checked)}
          />
          <span>{text.acknowledgment}</span>
        </label>
        <div role="alert">
          {problem && <p className="message error">{copyText.errors[problem]}</p>}
        </div>
        <div className="actions">
          <button type="button" onClick={onDecline}>
            {text.decline}
          </button>
          <button type="submit" className="primary" disabled={busy || !acknowledged}>
            {text.start}
          </button>
        </div>
      </form>
    </dialog>
  );
}

/** Keeps reading the name, because the patient may connect another microphone. */
function MicrophoneName({ language }: { language: Language }) {
  const text = messages[language].recording;
  const [name, setName] = useState<string | null>();

  useEffect(() => {
    let disposed = false;
    let timer: number | undefined;
    async function refresh() {
      const current = await microphoneName().catch(() => null);
      if (disposed) return;
      setName(current);
      timer = window.setTimeout(refresh, 1000);
    }
    void refresh();
    return () => {
      disposed = true;
      window.clearTimeout(timer);
    };
  }, []);

  return (
    <div role="status">
      {name === null && <p className="message error">{text.microphoneMissing}</p>}
      {name && <p>{text.microphone(name)}</p>}
    </div>
  );
}

/** Spreads -60 to 0 dBFS over the meter, closer to how loudness is heard. */
function loudness(peak: number) {
  return Math.min(1, Math.max(0, 1 + Math.log10(Math.max(peak, 1e-6)) / 3));
}
