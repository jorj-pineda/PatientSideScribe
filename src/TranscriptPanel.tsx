import { Fragment, type ReactNode, type Ref, useEffect, useId, useRef, useState } from "react";
import { type Language, messages } from "./i18n";
import {
  cancelTranscription,
  type Overlap,
  type OverlapInterval,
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
import { clockMs, clockTenths } from "./visit";

const pollMs = 500;
/** Often enough for a limit of five minutes. */
const activityMs = 1000;
const scrollGapMs = 500;

type Work = TranscriptionStatus | { state: "idle" | "starting" | "canceling" };

/** Mounted only while the visit is open, so locking the library removes the text. */
export function TranscriptPanel({
  language,
  visit,
  canCheckOverlap,
  onSkipTranscript,
  onPlayFrom,
  onSessionError,
}: {
  language: Language;
  visit: VisitDetails;
  canCheckOverlap: boolean;
  onSkipTranscript: () => void;
  onPlayFrom: (positionMs: number) => void;
  onSessionError: (error: unknown) => void;
}) {
  const text = messages[language].transcription;
  const visitId = visit.id;
  /** `null` until Rust has answered. */
  const [saved, setSaved] = useState<SavedTranscript | null>(null);
  const [spoken, setSpoken] = useState<SpokenLanguage>("auto");
  const [checkOverlap, setCheckOverlap] = useState(false);
  const [work, setWork] = useState<Work>({ state: "idle" });
  const sectionRef = useRef<HTMLElement>(null);
  const listRef = useRef<HTMLOListElement>(null);
  const statusRef = useRef<HTMLParagraphElement>(null);
  const headingId = useId();
  const choiceName = useId();
  const hintId = useId();
  const overlapHintId = useId();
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

  // Check the job first. If it finished while the visit was closed, reading
  // the file before the status could leave the previous transcript on screen.
  useEffect(() => {
    let disposed = false;
    async function reopen() {
      try {
        const job = await transcriptionStatus(visitId);
        if (disposed) return;
        const found = await savedTranscript(visitId);
        if (disposed) return;
        setSaved(found);
        if (job && job.state !== "done") setWork(job);
      } catch (error) {
        if (!disposed) onSessionError(error);
      }
    }
    void reopen();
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
      await startTranscription(visitId, spoken, checkOverlap && canCheckOverlap);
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
          <div className="choices">
            <label>
              <input
                type="checkbox"
                checked={checkOverlap && canCheckOverlap}
                disabled={busy || !canCheckOverlap}
                aria-describedby={overlapHintId}
                onChange={(event) => setCheckOverlap(event.target.checked)}
              />
              <span>{text.overlap.check}</span>
            </label>
            <p id={overlapHintId} className="secondary">
              {canCheckOverlap ? text.overlap.about : text.overlap.needsModel}
            </p>
          </div>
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
          <OverlapResult overlap={saved.overlap} text={text.overlap} />
          {!hasSpeech && <p>{text.noSpeech}</p>}
          {visit.playable && hasSpeech && (
            <>
              <p className="secondary">{text.playHint}</p>
              <button type="button" className="skip-transcript" onClick={onSkipTranscript}>
                {text.skipTranscript}
              </button>
            </>
          )}
          <Entries
            ref={listRef}
            entries={saved.entries}
            overlaps={saved.overlap.state === "completed" ? saved.overlap.intervals : []}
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

type TranscriptText = (typeof messages)[Language]["transcription"];

function OverlapResult({ overlap, text }: { overlap: Overlap; text: TranscriptText["overlap"] }) {
  if (overlap.state === "completed") {
    return <p className="secondary">{overlap.intervals.length > 0 ? text.marked : text.unmarked}</p>;
  }
  return (
    <p className={overlap.state === "unavailable" ? "message error" : "secondary"}>
      {text[overlap.state]}
    </p>
  );
}

/** Hearing the second before helps to tell the voices apart. */
const leadInMs = 1000;

function meets(entry: TranscriptEntry, { startMs, endMs }: OverlapInterval) {
  return entry.kind === "speech" && entry.startMs < endMs && entry.endMs > startMs;
}

/** Starts a little early, but never in a gap, where playback would stop. */
function replayStart({ startMs }: OverlapInterval, entries: TranscriptEntry[]) {
  const gapEnds = entries
    .filter((entry) => entry.kind === "gap" && entry.endMs <= startMs)
    .map((entry) => entry.endMs);
  return Math.max(0, startMs - leadInMs, ...gapEnds);
}

function Entries({
  ref,
  entries,
  overlaps,
  playableMs,
  text,
  onPlayFrom,
}: {
  ref: Ref<HTMLOListElement>;
  entries: TranscriptEntry[];
  overlaps: OverlapInterval[];
  /** Anything that starts here or later has no audio to play. */
  playableMs: number;
  text: TranscriptText;
  onPlayFrom: (positionMs: number) => void;
}) {
  // Each interval gets one warning, on the first line it meets. Without such a
  // line, it goes between the lines by its time.
  const warnings = overlaps.map((interval) => ({
    interval,
    line: entries.findIndex((entry) => meets(entry, interval)),
    before: entries.findIndex((entry) => entry.startMs >= interval.startMs),
  }));
  const show = ({ interval }: (typeof warnings)[number]) => (
    <OverlapWarning
      key={interval.startMs}
      interval={interval}
      playFromMs={interval.startMs < playableMs ? replayStart(interval, entries) : null}
      text={text.overlap}
      onPlayFrom={onPlayFrom}
    />
  );
  const unaligned = (index: number) =>
    warnings
      .filter(({ line, before }) => line === -1 && before === index)
      .map((warning) => <li key={warning.interval.startMs}>{show(warning)}</li>);

  return (
    <ol ref={ref} className="transcript timed">
      {entries.map((entry, index) => {
        const overlapping = overlaps.some((interval) => meets(entry, interval));
        const own = warnings.filter(({ line }) => line === index);
        return (
          <Fragment key={index}>
            {unaligned(index)}
            <Line
              entry={entry}
              playable={entry.kind === "speech" && entry.startMs < playableMs}
              overlapping={overlapping}
              text={text}
              onPlayFrom={onPlayFrom}
            >
              {own.map(show)}
              {overlapping && own.length === 0 && (
                <p className="overlap">{text.overlap.warning}</p>
              )}
            </Line>
          </Fragment>
        );
      })}
      {unaligned(-1)}
    </ol>
  );
}

function OverlapWarning({
  interval,
  playFromMs,
  text,
  onPlayFrom,
}: {
  interval: OverlapInterval;
  /** `null` if there is no audio to play. */
  playFromMs: number | null;
  text: TranscriptText["overlap"];
  onPlayFrom: (positionMs: number) => void;
}) {
  return (
    <div className="overlap">
      <p>
        <strong>{text.warning}</strong>{" "}
        <span className="time">
          {clockTenths(interval.startMs)}–{clockTenths(interval.endMs)}
        </span>
      </p>
      {playFromMs !== null && (
        <button type="button" onClick={() => onPlayFrom(playFromMs)}>
          <span aria-hidden="true">▶</span> {text.review(clockTenths(playFromMs))}
        </button>
      )}
    </div>
  );
}

function Line({
  entry,
  playable,
  overlapping,
  text,
  onPlayFrom,
  children,
}: {
  entry: TranscriptEntry;
  playable: boolean;
  overlapping: boolean;
  text: TranscriptText;
  onPlayFrom: (positionMs: number) => void;
  children: ReactNode;
}) {
  const [from, until] = [clockMs(entry.startMs), clockMs(entry.endMs)];
  const time = `${from}–${until}`;
  const mark = overlapping ? "overlapping" : "";
  if (entry.kind === "gap" || !playable) {
    return (
      <li className={mark}>
        <span className="time">{time}</span>
        {entry.kind === "gap" ? (
          <p className="message error">{text.gap(from, until)}</p>
        ) : (
          // The model's words, in a language the app does not know for sure.
          <p lang="">{entry.text}</p>
        )}
        {children}
      </li>
    );
  }
  const play = () => onPlayFrom(entry.startMs);
  return (
    <li className={`playable ${mark}`}>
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
      {children}
    </li>
  );
}
