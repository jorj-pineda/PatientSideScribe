import { useEffect, useId, useRef, useState } from "react";
import { type Language, messages } from "./i18n";
import {
  cancelTranscription,
  type SpokenLanguage,
  spokenLanguages,
  startTranscription,
  toTranscriptionError,
  type TranscriptEntry,
  type TranscriptionStatus,
  transcriptionStatus,
} from "./transcription";
import { clockMs } from "./visit";

const pollMs = 500;

type Work = TranscriptionStatus | { state: "idle" } | { state: "starting" };

/** Mounted only while the visit is unlocked, so locking removes the text. */
export function TranscriptPanel({
  language,
  visitId,
  onSessionError,
}: {
  language: Language;
  visitId: string;
  onSessionError: (error: unknown) => void;
}) {
  const text = messages[language].transcription;
  const [spoken, setSpoken] = useState<SpokenLanguage>("auto");
  const [work, setWork] = useState<Work>({ state: "idle" });
  const sectionRef = useRef<HTMLElement>(null);
  const statusRef = useRef<HTMLParagraphElement>(null);
  const headingId = useId();
  const choiceName = useId();
  const hintId = useId();
  const progressId = useId();
  const { state } = work;
  const working = state === "loading" || state === "transcribing";
  const busy = working || state === "starting";

  // The button that started a step is gone afterward. Leave focus alone if the
  // patient has moved on to something else.
  useEffect(() => {
    const focused = document.activeElement;
    if (focused === document.body || sectionRef.current?.contains(focused)) {
      statusRef.current?.focus();
    }
  }, [busy]);

  useEffect(() => {
    if (!working) return;
    let disposed = false;
    let timer: number | undefined;
    async function refresh() {
      try {
        const next = await transcriptionStatus(visitId);
        if (disposed) return;
        setWork(next ?? { state: "idle" });
        timer = window.setTimeout(refresh, pollMs);
      } catch (error) {
        if (!disposed) onSessionError(error);
      }
    }
    void refresh();
    return () => {
      disposed = true;
      window.clearTimeout(timer);
    };
  }, [working, visitId]);

  async function start() {
    setWork({ state: "starting" });
    try {
      await startTranscription(visitId, spoken);
      setWork({ state: "loading" });
    } catch (failure) {
      const error = toTranscriptionError(failure);
      if (error === "locked") onSessionError(error);
      else setWork({ state: "failed", error });
    }
  }

  async function cancel() {
    setWork({ state: "failed", error: "canceled" });
    try {
      await cancelTranscription(visitId);
    } catch (error) {
      onSessionError(error);
    }
  }

  return (
    <section ref={sectionRef} className="transcription" aria-labelledby={headingId}>
      <h4 id={headingId}>{text.heading}</h4>
      <p className="secondary">{text.temporary}</p>

      <fieldset className="choices" disabled={busy} aria-describedby={hintId}>
        <legend>{text.spoken}</legend>
        <p id={hintId} className="secondary">
          {text.wrongLanguage}
        </p>
        {spokenLanguages.map((option) => (
          <label key={option}>
            <input
              type="radio"
              name={choiceName}
              value={option}
              checked={option === spoken}
              onChange={() => setSpoken(option)}
            />
            <span>{text.languages[option]}</span>
          </label>
        ))}
      </fieldset>

      <div role="status">
        {busy && (
          <p ref={statusRef} tabIndex={-1} className="message">
            {state === "transcribing" ? text.transcribing : text.loading}
          </p>
        )}
        {work.state === "failed" && (
          <p ref={statusRef} tabIndex={-1} className="message error">
            {text.errors[work.error]}
          </p>
        )}
        {work.state === "done" && (
          <p ref={statusRef} tabIndex={-1} className="message">
            {work.entries.some((entry) => entry.kind === "speech") ? text.done : text.noSpeech}
          </p>
        )}
      </div>
      {work.state === "transcribing" && (
        <div className="transcription-progress">
          <label htmlFor={progressId}>{text.progress}</label>
          <progress id={progressId} max={100} value={work.percent} />
          <span aria-hidden="true">{work.percent}%</span>
        </div>
      )}
      {busy ? (
        <button type="button" disabled={!working} onClick={() => void cancel()}>
          {text.cancel}
        </button>
      ) : (
        <button type="button" onClick={() => void start()}>
          {state === "done" ? text.again : text.start}
        </button>
      )}

      {work.state === "done" && (
        <>
          <p className="notice">{text.warning}</p>
          <Entries entries={work.entries} gap={text.gap} />
        </>
      )}
    </section>
  );
}

function Entries({
  entries,
  gap,
}: {
  entries: TranscriptEntry[];
  gap: (from: string, until: string) => string;
}) {
  return (
    <ol className="transcript timed">
      {entries.map((entry, index) => {
        const [from, until] = [clockMs(entry.startMs), clockMs(entry.endMs)];
        return (
          <li key={index}>
            <span className="time">
              {from}–{until}
            </span>
            {entry.kind === "gap" ? (
              <p className="message error">{gap(from, until)}</p>
            ) : (
              // The model's words, in a language the app does not know for sure.
              <p lang="">{entry.text}</p>
            )}
          </li>
        );
      })}
    </ol>
  );
}
