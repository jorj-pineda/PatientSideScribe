import { type Ref, useEffect, useId, useRef, useState } from "react";
import { type Language, messages } from "./i18n";
import {
  cancelTranscription,
  type SavedTranscript,
  savedTranscript,
  type SpokenLanguage,
  spokenLanguages,
  startTranscription,
  toTranscriptionError,
  type TranscriptEntry,
  transcriptUsed,
  type TranscriptionStatus,
  transcriptionStatus,
} from "./transcription";
import type { VisitDetails } from "./library";
import { clockMs } from "./visit";

const pollMs = 500;
/** Often enough for a limit of five minutes. */
const activityMs = 1000;
const scrollGapMs = 500;

type Work = TranscriptionStatus | { state: "idle" | "starting" | "canceling" };

/** Mounted only while the visit is open, so locking the library removes the text. */
export function TranscriptPanel({
  language,
  visit,
  onPlayFrom,
  onSessionError,
}: {
  language: Language;
  visit: VisitDetails;
  onPlayFrom: (positionMs: number) => void;
  onSessionError: (error: unknown) => void;
}) {
  const text = messages[language].transcription;
  const visitId = visit.id;
  /** `null` until Rust has answered. */
  const [saved, setSaved] = useState<SavedTranscript | null>(null);
  const [spoken, setSpoken] = useState<SpokenLanguage>("auto");
  const [work, setWork] = useState<Work>({ state: "idle" });
  const sectionRef = useRef<HTMLElement>(null);
  const listRef = useRef<HTMLOListElement>(null);
  const statusRef = useRef<HTMLParagraphElement>(null);
  const headingId = useId();
  const choiceName = useId();
  const hintId = useId();
  const progressId = useId();
  const { state } = work;
  const working = state === "loading" || state === "transcribing";
  const busy = working || state === "starting" || state === "canceling";
  const hasSpeech =
    saved?.state === "ready" && saved.entries.some((entry) => entry.kind === "speech");

  // The button that started a step is gone afterward. Leave focus alone if the
  // patient has moved on to something else.
  useEffect(() => {
    const focused = document.activeElement;
    if (focused === document.body || sectionRef.current?.contains(focused)) {
      statusRef.current?.focus();
    }
  }, [busy]);

  useEffect(() => {
    let disposed = false;
    savedTranscript(visitId).then(
      (found) => {
        if (!disposed) setSaved(found);
      },
      (error) => {
        if (!disposed) onSessionError(error);
      },
    );
    return () => {
      disposed = true;
    };
  }, [visitId]);

  // It may have kept running while the visit was closed or the library locked.
  useEffect(() => {
    let disposed = false;
    transcriptionStatus(visitId).then(
      (found) => {
        if (disposed || !found || found.state === "done") return;
        setWork((current) => (current.state === "idle" ? found : current));
      },
      (error) => {
        if (!disposed) onSessionError(error);
      },
    );
    return () => {
      disposed = true;
    };
  }, [visitId]);

  useEffect(() => {
    if (!working) return;
    let disposed = false;
    let timer: number | undefined;
    async function refresh() {
      try {
        const next = await transcriptionStatus(visitId);
        if (disposed) return;
        if (next?.state === "done" || next?.state === "failed") {
          const found = await savedTranscript(visitId);
          if (disposed) return;
          setSaved(found);
        }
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

  const hasText = saved?.state === "ready";
  useEffect(() => {
    if (!hasText || !listRef.current) return;
    return watchReading(listRef.current, () => {
      transcriptUsed(visitId).catch(onSessionError);
    });
  }, [hasText, visitId]);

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
    setWork({ state: "canceling" });
    try {
      const ended = await cancelTranscription(visitId);
      if (ended) setSaved(await savedTranscript(visitId));
      setWork(ended ?? { state: "failed", error: "canceled" });
    } catch (error) {
      onSessionError(error);
    }
  }

  if (!visit.playable && (!saved || saved.state === "none")) return null;

  return (
    <section ref={sectionRef} className="transcription" aria-labelledby={headingId}>
      <h4 id={headingId}>{text.heading}</h4>
      {visit.playable && (
        <>
          <p className="secondary">
            {text.about} {visit.key === "passphrase" && text.stopsOnClose}
          </p>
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
        </>
      )}

      <div role="status">
        {!saved && <p className="message">{text.opening}</p>}
        {busy && (
          <p ref={statusRef} tabIndex={-1} className="message">
            {state === "transcribing" && text.transcribing}
            {state === "canceling" && text.canceling}
            {(state === "starting" || state === "loading") && text.loading}
          </p>
        )}
        {work.state === "failed" && (
          <p ref={statusRef} tabIndex={-1} className="message error">
            {text.errors[work.error]}
          </p>
        )}
        {state === "done" && saved?.state === "ready" && (
          <p ref={statusRef} tabIndex={-1} className="message">
            {text.done}
          </p>
        )}
        {saved?.state === "unreadable" && <p className="message error">{text.unreadable}</p>}
      </div>
      {work.state === "transcribing" && (
        <div className="transcription-progress">
          <label htmlFor={progressId}>{text.progress}</label>
          <progress id={progressId} max={100} value={work.percent} />
          <span aria-hidden="true">{work.percent}%</span>
        </div>
      )}
      {busy && (
        <button type="button" disabled={!working} onClick={() => void cancel()}>
          {text.cancel}
        </button>
      )}
      {!busy && visit.playable && (
        <button type="button" disabled={!saved} onClick={() => void start()}>
          {!saved || saved.state === "none" ? text.start : text.again}
        </button>
      )}

      {saved?.state === "ready" && (
        <>
          {(busy || state === "failed") && <p>{text.earlier}</p>}
          <p className="notice">{text.warning}</p>
          <p className="secondary">{text.chosenLanguage(text.languages[saved.language])}</p>
          {!hasSpeech && <p>{text.noSpeech}</p>}
          {visit.playable && hasSpeech && <p className="secondary">{text.playHint}</p>}
          <Entries
            ref={listRef}
            entries={saved.entries}
            playableMs={visit.playable ? visit.durationMs : 0}
            text={text}
            onPlayFrom={onPlayFrom}
          />
        </>
      )}
    </section>
  );
}

/**
 * Reports scrolling, selecting, and keys in the transcript. Never reports what
 * the app does by itself, so an unattended screen still locks.
 */
function watchReading(list: HTMLElement, onRead: () => void) {
  const ended = new AbortController();
  const passive = { passive: true, signal: ended.signal };
  let reported = -Infinity;
  let scrolled = -Infinity;

  function report() {
    const now = performance.now();
    if (now - reported < activityMs) return;
    reported = now;
    onRead();
  }
  function isInView() {
    const { top, bottom } = list.getBoundingClientRect();
    return bottom > 0 && top < window.innerHeight;
  }

  list.addEventListener("wheel", report, passive);
  list.addEventListener("touchmove", report, passive);
  // Page Down and the arrow keys scroll while nothing has focus.
  document.addEventListener(
    "keydown",
    ({ target }) => {
      if (list.contains(target as Node) || (target === document.body && isInView())) report();
    },
    passive,
  );
  document.addEventListener(
    "selectionchange",
    () => {
      const selection = window.getSelection();
      if (selection && !selection.isCollapsed && list.contains(selection.focusNode)) report();
    },
    passive,
  );
  // Dragging the scroll bar sends nothing else. When the app moves the focus
  // or adds text, the page scrolls once, so one event alone does not count.
  document.addEventListener(
    "scroll",
    () => {
      const now = performance.now();
      if (now - scrolled < scrollGapMs && isInView()) report();
      scrolled = now;
    },
    passive,
  );
  return () => ended.abort();
}

function Entries({
  ref,
  entries,
  playableMs,
  text,
  onPlayFrom,
}: {
  ref: Ref<HTMLOListElement>;
  entries: TranscriptEntry[];
  /** A line that starts here or later has no audio to play. */
  playableMs: number;
  text: (typeof messages)[Language]["transcription"];
  onPlayFrom: (positionMs: number) => void;
}) {
  return (
    <ol ref={ref} className="transcript timed">
      {entries.map((entry, index) => {
        const [from, until] = [clockMs(entry.startMs), clockMs(entry.endMs)];
        const time = `${from}–${until}`;
        if (entry.kind === "gap" || entry.startMs >= playableMs) {
          return (
            <li key={index}>
              <span className="time">{time}</span>
              {entry.kind === "gap" ? (
                <p className="message error">{text.gap(from, until)}</p>
              ) : (
                // The model's words, in a language the app does not know for sure.
                <p lang="">{entry.text}</p>
              )}
            </li>
          );
        }
        const play = () => onPlayFrom(entry.startMs);
        return (
          <li key={index} className="playable">
            <button type="button" className="time" aria-label={text.playLine(time)} onClick={play}>
              <span aria-hidden="true">▶</span> {time}
            </button>
            <p
              lang=""
              onClick={() => {
                // Dragging over the text selects it for copying.
                if (window.getSelection()?.isCollapsed !== false) play();
              }}
            >
              {entry.text}
            </p>
          </li>
        );
      })}
    </ol>
  );
}
