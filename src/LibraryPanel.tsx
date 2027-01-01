import { type FormEvent, type RefObject, useEffect, useId, useRef, useState } from "react";
import { formatTime, type Language, type LibraryMessage, messages } from "./i18n";
import { LibraryKey } from "./LibraryKey";
import {
  closeVisit,
  deleteLockedVisit,
  deleteVisit,
  type ListedVisit,
  type Listing,
  listVisits,
  openVisit,
  playbackStatus,
  toLibraryError,
  type VisitDetails,
} from "./library";
import { PassphraseField, takeSecrets } from "./PassphraseField";
import { cancelTranscription, type TranscriptionStatus } from "./transcription";
import { TranscriptPanel } from "./TranscriptPanel";
import type { LibraryStatus } from "./useLibraryStatus";
import { clockMs } from "./visit";
import { type PlayerControls, VisitPlayer } from "./VisitPlayer";

const lockCheckMs = 1000;

/** At most one visit is selected, and Rust opens at most one. */
type Selection =
  | { status: "none" }
  | { status: "asking" | "opening" | "deleting"; id: string }
  | OpenSelection;

type OpenSelection = { status: "open"; id: string; visit: VisitDetails };

/** Mounted only while nothing records, so it reads the list again afterward. */
export function LibraryPanel({
  language,
  status,
  canCheckOverlap,
  onChanged,
}: {
  language: Language;
  status: LibraryStatus;
  /** Whether the optional model has been added. */
  canCheckOverlap: boolean;
  /** Asks Rust again after something here changed the library. */
  onChanged: () => Promise<void>;
}) {
  const text = messages[language].library;
  const [listing, setListing] = useState<Listing | null>(null);
  const [selection, setSelection] = useState<Selection>({ status: "none" });
  const latestSelection = useRef(selection);
  const [message, setMessage] = useState<LibraryMessage | null>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const messageRef = useRef<HTMLParagraphElement>(null);
  const headingId = useId();
  const busy = selection.status === "opening" || selection.status === "deleting";
  const view = status.state === "known" ? status.view : null;

  // The control that started a task is often gone when it ends.
  useEffect(() => {
    const focused = document.activeElement;
    if (!message || (focused !== document.body && !listRef.current?.contains(focused))) return;
    messageRef.current?.focus();
  }, [message]);

  useEffect(() => {
    void refresh();
  }, []);

  useEffect(() => {
    if (selection.status !== "open") return;
    let asking = false;
    async function check(opened: OpenSelection) {
      if (asking) return;
      asking = true;
      try {
        await playbackStatus(opened.id);
      } catch (error) {
        closeIfStillSelected(opened, error);
      } finally {
        asking = false;
      }
    }
    const checkNow = () => void check(selection);
    const timer = window.setInterval(checkNow, lockCheckMs);
    window.addEventListener("focus", checkNow);
    document.addEventListener("visibilitychange", checkNow);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", checkNow);
      document.removeEventListener("visibilitychange", checkNow);
    };
  }, [selection]);

  // Whichever answer comes first takes the visit off the page.
  useEffect(() => {
    if (view?.unlocked === false && selection.status === "open" && selection.visit.key === "library") {
      select({ status: "none" });
    }
  }, [view, selection]);

  function select(next: Selection) {
    latestSelection.current = next;
    setSelection(next);
  }

  function closeIfStillSelected(opened: OpenSelection, error: unknown) {
    if (latestSelection.current !== opened) return;
    const key = toLibraryError(error);
    if (key !== "locked") {
      void close({ status: "none" }, { kind: "error", key });
      return;
    }
    select({ status: "none" });
    // `LibraryKey` says it when the library itself locked.
    if (opened.visit.key === "passphrase") setMessage({ kind: "error", key });
    void onChanged();
  }

  function fail(error: unknown) {
    setMessage({ kind: "error", key: toLibraryError(error) });
  }

  async function refresh() {
    const before = latestSelection.current;
    try {
      const updated = await listVisits();
      if (
        before.status === "open" &&
        before === latestSelection.current &&
        !updated.visits.some((v) => v.id === before.id)
      ) {
        await closeVisit();
        if (before === latestSelection.current) select({ status: "none" });
      }
      setListing(updated);
    } catch (error) {
      fail(error);
    }
    await onChanged();
  }

  async function close(next: Selection, result: LibraryMessage | null) {
    setMessage(null);
    try {
      await closeVisit();
      select(next);
      setMessage(result);
    } catch (error) {
      fail(error);
    }
  }

  async function open({ id, key }: ListedVisit, passphrase: string | null) {
    setMessage(null);
    select({ status: "opening", id });
    try {
      select({ status: "open", id, visit: await openVisit(id, passphrase) });
    } catch (error) {
      select(key === "passphrase" ? { status: "asking", id } : { status: "none" });
      fail(error);
    }
  }

  async function remove(id: string, work: (id: string) => Promise<void>) {
    setMessage(null);
    select({ status: "deleting", id });
    try {
      await work(id);
      setMessage({ kind: "success", key: "deleted" });
    } catch (error) {
      fail(error);
    }
    // Rust closes the visit even if it could not delete it.
    select({ status: "none" });
    await refresh();
  }

  async function cancelJob(id: string) {
    try {
      await cancelTranscription(id);
    } catch (error) {
      fail(error);
    }
    await onChanged();
  }

  return (
    <section className="card panel library" aria-labelledby={headingId}>
      <h2 id={headingId}>{text.heading}</h2>
      <LibraryKey language={language} status={status} onChanged={onChanged} />

      <div ref={listRef} className="recordings">
        <p role="status" className="task">
          {selection.status === "opening" && text.opening}
          {selection.status === "deleting" && text.deleting}
        </p>
        <div role="status">
          {message && (
            <p ref={messageRef} tabIndex={-1} className={`message ${message.kind}`}>
              {message.kind === "error" ? text.errors[message.key] : text.successes[message.key]}
            </p>
          )}
        </div>

        {listing && listing.visits.length === 0 && <p>{text.empty}</p>}
        {listing && listing.visits.length > 0 && (
          <>
            <p className="secondary">{text.estimates}</p>
            <ol className="visits">
              {listing.visits.map((visit) => (
                <VisitRow
                  key={visit.id}
                  busy={busy}
                  language={language}
                  libraryUnlocked={view?.unlocked === true}
                  canCheckOverlap={canCheckOverlap}
                  listed={visit}
                  selection={
                    selection.status !== "none" && selection.id === visit.id ? selection : null
                  }
                  transcription={
                    view?.transcription?.visitId === visit.id ? view.transcription.status : null
                  }
                  onAsk={() => void close({ status: "asking", id: visit.id }, null)}
                  onCancel={() => {
                    setMessage(null);
                    select({ status: "none" });
                  }}
                  onCancelTranscription={() => void cancelJob(visit.id)}
                  onOpen={(passphrase) => void open(visit, passphrase)}
                  onClose={() =>
                    void close({ status: "none" }, { kind: "success", key: "closed" })
                  }
                  onDelete={() => void remove(visit.id, deleteVisit)}
                  onDeleteLocked={() => void remove(visit.id, deleteLockedVisit)}
                  onSessionError={(error) => {
                    if (selection.status === "open") closeIfStillSelected(selection, error);
                  }}
                />
              ))}
            </ol>
          </>
        )}
        {listing && listing.skipped > 0 && (
          <p className="message error">{text.skipped(listing.skipped)}</p>
        )}
        <button type="button" disabled={busy} onClick={() => void refresh()}>
          {text.refresh}
        </button>
      </div>
    </section>
  );
}

function VisitRow({
  busy,
  language,
  libraryUnlocked,
  canCheckOverlap,
  listed,
  selection,
  transcription,
  onAsk,
  onCancel,
  onCancelTranscription,
  onOpen,
  onClose,
  onDelete,
  onDeleteLocked,
  onSessionError,
}: {
  busy: boolean;
  language: Language;
  libraryUnlocked: boolean;
  canCheckOverlap: boolean;
  listed: ListedVisit;
  selection: Exclude<Selection, { status: "none" }> | null;
  transcription: TranscriptionStatus | null;
  onAsk: () => void;
  onCancel: () => void;
  onCancelTranscription: () => void;
  onOpen: (passphrase: string | null) => void;
  onClose: () => void;
  onDelete: () => void;
  onDeleteLocked: () => void;
  onSessionError: (error: unknown) => void;
}) {
  const text = messages[language].library;
  const titleId = useId();
  const openId = useId();
  const deleteId = useId();
  const openButton = useRef<HTMLButtonElement>(null);
  const deleteButton = useRef<HTMLButtonElement>(null);
  const restoreOpenFocus = useRef(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const asking = selection !== null && selection.status !== "open" && listed.key === "passphrase";

  useEffect(() => {
    if (asking || !restoreOpenFocus.current) return;
    restoreOpenFocus.current = false;
    openButton.current?.focus();
  }, [asking]);

  if (selection?.status === "open") {
    return (
      <li>
        <OpenVisit
          language={language}
          visit={selection.visit}
          canCheckOverlap={canCheckOverlap}
          onDelete={onDelete}
          onClose={onClose}
          onSessionError={onSessionError}
        />
      </li>
    );
  }

  const about =
    listed.fileDateUnixMs === null
      ? text.unknownDate
      : text.startedAbout(formatTime(listed.fileDateUnixMs, language, "short"));
  const length =
    listed.audioFiles === 0 ? text.noAudioFiles : text.upTo(clockMs(listed.maxDurationMs));

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const [passphrase] = takeSecrets(event.currentTarget, ["passphrase"]);
    onOpen(passphrase);
  }

  return (
    <li>
      <div>
        <h3 id={titleId}>{about}</h3>
        <p className="secondary">{length}</p>
        {!listed.hasEndFile && <p className="secondary">{text.noEndFile}</p>}
        {listed.key === "passphrase" && <p className="secondary">{text.ownPassphrase}</p>}
        {listed.key === "unknown" && <p className="message error">{text.unknownKey}</p>}
      </div>
      {transcription && (
        <ClosedTranscription
          language={language}
          status={transcription}
          onCancel={onCancelTranscription}
        />
      )}
      {asking && (
        <form aria-labelledby={titleId} onSubmit={submit}>
          <fieldset disabled={busy}>
            <PassphraseField
              autoFocus
              name="passphrase"
              label={text.passphrase}
              autoComplete="current-password"
            />
            <div className="actions">
              <button type="submit" className="primary">
                {text.unlock}
              </button>
              <button
                type="button"
                onClick={() => {
                  restoreOpenFocus.current = true;
                  onCancel();
                }}
              >
                {text.cancel}
              </button>
            </div>
          </fieldset>
        </form>
      )}
      {!asking && (
        <div className="actions">
          {(listed.key === "passphrase" || (listed.key === "library" && libraryUnlocked)) && (
            <button
              ref={openButton}
              id={openId}
              type="button"
              disabled={busy}
              aria-labelledby={`${openId} ${titleId}`}
              onClick={() => (listed.key === "passphrase" ? onAsk() : onOpen(null))}
            >
              {listed.key === "passphrase" ? text.choose : text.open}
            </button>
          )}
          <button
            ref={deleteButton}
            id={deleteId}
            type="button"
            className="danger"
            disabled={busy}
            aria-labelledby={`${deleteId} ${titleId}`}
            onClick={() => dialog.current?.showModal()}
          >
            {text.deleteLocked}
          </button>
        </div>
      )}
      <DeleteDialog
        ref={dialog}
        returnFocusTo={deleteButton}
        language={language}
        title={text.deleteLockedTitle}
        warning={text.deleteLockedWarning(about, length)}
        onDelete={onDeleteLocked}
      />
    </li>
  );
}

/** Says how the work is going, and nothing about what was said. */
function ClosedTranscription({
  language,
  status,
  onCancel,
}: {
  language: Language;
  status: TranscriptionStatus;
  onCancel: () => void;
}) {
  const text = messages[language].transcription;
  const progressId = useId();
  const working = status.state === "loading" || status.state === "transcribing";
  return (
    <div className="closed-transcription">
      <p role="status" className={`message ${status.state === "failed" ? "error" : ""}`}>
        {status.state === "loading" && text.loading}
        {status.state === "transcribing" && text.transcribing}
        {status.state === "done" && text.done}
        {status.state === "failed" && text.errors[status.error]}
      </p>
      {status.state === "transcribing" && (
        <div className="transcription-progress">
          <label htmlFor={progressId}>{text.progress}</label>
          <progress id={progressId} max={100} value={status.percent} />
          <span aria-hidden="true">{status.percent}%</span>
        </div>
      )}
      {working && (
        <button type="button" onClick={onCancel}>
          {text.cancel}
        </button>
      )}
    </div>
  );
}

function DeleteDialog({
  ref,
  returnFocusTo,
  language,
  title,
  warning,
  onDelete,
}: {
  ref: RefObject<HTMLDialogElement | null>;
  returnFocusTo: RefObject<HTMLButtonElement | null>;
  language: Language;
  title: string;
  warning: string;
  onDelete: () => void;
}) {
  const text = messages[language].library;
  const titleId = useId();
  const textId = useId();
  const confirmed = useRef(false);
  return (
    <dialog
      ref={ref}
      className="card"
      aria-labelledby={titleId}
      aria-describedby={textId}
      onClose={() => {
        if (confirmed.current) {
          confirmed.current = false;
          return;
        }
        returnFocusTo.current?.focus();
      }}
    >
      <div>
        <h2 id={titleId}>{title}</h2>
        <p id={textId}>{warning}</p>
        <div className="actions">
          <button type="button" autoFocus onClick={() => ref.current?.close()}>
            {text.keep}
          </button>
          <button
            type="button"
            className="danger"
            onClick={() => {
              confirmed.current = true;
              ref.current?.close();
              onDelete();
            }}
          >
            {text.confirmDelete}
          </button>
        </div>
      </div>
    </dialog>
  );
}

function OpenVisit({
  language,
  visit,
  canCheckOverlap,
  onDelete,
  onClose,
  onSessionError,
}: {
  language: Language;
  visit: VisitDetails;
  canCheckOverlap: boolean;
  onDelete: () => void;
  onClose: () => void;
  onSessionError: (error: unknown) => void;
}) {
  const text = messages[language].library;
  const recordingText = messages[language].recording;
  const heading = useRef<HTMLHeadingElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const player = useRef<PlayerControls>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const deleteButton = useRef<HTMLButtonElement>(null);
  const { ending } = visit;
  const confirmedAt = formatTime(visit.confirmedAtUnixMs, language);
  const length = clockMs(visit.durationMs);

  useEffect(() => heading.current?.focus(), []);

  return (
    <div className="open-visit">
      <h3 ref={heading} tabIndex={-1}>
        {confirmedAt}
      </h3>
      <p>{recordingText.consentRecord(confirmedAt, visit.promptVersion)}</p>
      <p className={ending.kind === "stopped" ? "" : "message error"}>
        {text.endings[ending.kind]}
        {ending.kind === "interrupted" && ` ${recordingText.interruptions[ending.reason]}`}
      </p>
      {visit.missingParts > 0 && (
        <p className="message error">{text.missingParts(visit.missingParts)}</p>
      )}
      {visit.mismatched && <p className="message error">{text.mismatched}</p>}
      {visit.possibleGaps > 0 && (
        <p className="message error">{recordingText.possibleGaps}</p>
      )}

      {visit.playable ? (
        <VisitPlayer
          language={language}
          visit={visit}
          controls={player}
          onError={onSessionError}
        />
      ) : (
        <p className="message error">{text.notPlayable}</p>
      )}
      <TranscriptPanel
        language={language}
        visit={visit}
        canCheckOverlap={canCheckOverlap}
        onSkipTranscript={() => closeButton.current?.focus()}
        onPlayFrom={(positionMs) => player.current?.playFrom(positionMs)}
        onSessionError={onSessionError}
      />

      <div className="actions">
        <button ref={closeButton} type="button" onClick={onClose}>
          {text.close}
        </button>
        <button
          ref={deleteButton}
          type="button"
          className="danger"
          onClick={() => dialog.current?.showModal()}
        >
          {text.delete}
        </button>
      </div>

      <DeleteDialog
        ref={dialog}
        returnFocusTo={deleteButton}
        language={language}
        title={text.deleteTitle}
        warning={text.deleteWarning(confirmedAt, length)}
        onDelete={onDelete}
      />
    </div>
  );
}
