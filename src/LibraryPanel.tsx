import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { formatTime, type Language, type LibraryMessage, messages } from "./i18n";
import {
  deleteVisit,
  type ListedVisit,
  type Listing,
  listVisits,
  lockVisit,
  playbackStatus,
  toLibraryError,
  unlockVisit,
  type VisitDetails,
} from "./library";
import { PassphraseField, takeSecrets } from "./PassphraseField";
import { TranscriptPanel } from "./TranscriptPanel";
import { clockMs } from "./visit";
import { type PlayerControls, VisitPlayer } from "./VisitPlayer";

const lockCheckMs = 1000;

/** At most one visit is selected, and Rust holds at most one key. */
type Selection =
  | { status: "none" }
  | { status: "asking" | "unlocking" | "deleting"; id: string }
  | OpenSelection;

type OpenSelection = { status: "open"; id: string; visit: VisitDetails };

/** Mounted only while nothing records, so it reads the list again afterward. */
export function LibraryPanel({ language }: { language: Language }) {
  const text = messages[language].library;
  const [listing, setListing] = useState<Listing | null>(null);
  const [selection, setSelection] = useState<Selection>({ status: "none" });
  const latestSelection = useRef(selection);
  const [message, setMessage] = useState<LibraryMessage | null>(null);
  const panelRef = useRef<HTMLElement>(null);
  const messageRef = useRef<HTMLParagraphElement>(null);
  const headingId = useId();
  const busy = selection.status === "unlocking" || selection.status === "deleting";

  // The control that started a task is often gone when it ends.
  useEffect(() => {
    const focused = document.activeElement;
    if (!message || (focused !== document.body && !panelRef.current?.contains(focused))) return;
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

  function select(next: Selection) {
    latestSelection.current = next;
    setSelection(next);
  }

  function closeIfStillSelected(opened: OpenSelection, error: unknown) {
    if (latestSelection.current !== opened) return;
    const key = toLibraryError(error);
    if (key === "locked") {
      select({ status: "none" });
      setMessage({ kind: "error", key });
    } else {
      void lock({ status: "none" }, { kind: "error", key });
    }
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
        await lockVisit();
        if (before === latestSelection.current) select({ status: "none" });
      }
      setListing(updated);
    } catch (error) {
      fail(error);
    }
  }

  async function lock(next: Selection, success: LibraryMessage | null) {
    setMessage(null);
    try {
      await lockVisit();
      select(next);
      setMessage(success);
    } catch (error) {
      fail(error);
    }
  }

  async function unlock(id: string, passphrase: string) {
    setMessage(null);
    select({ status: "unlocking", id });
    try {
      select({ status: "open", id, visit: await unlockVisit(id, passphrase) });
    } catch (error) {
      select({ status: "asking", id });
      fail(error);
    }
  }

  async function remove(id: string) {
    setMessage(null);
    select({ status: "deleting", id });
    try {
      await deleteVisit(id);
      setMessage({ kind: "success", key: "deleted" });
    } catch (error) {
      fail(error);
    }
    // Rust locks the visit even if it could not delete it.
    select({ status: "none" });
    await refresh();
  }

  return (
    <section ref={panelRef} className="card panel library" aria-labelledby={headingId}>
      <h2 id={headingId}>{text.heading}</h2>
      <p>{text.about}</p>
      <p role="status" className="task">
        {selection.status === "unlocking" && text.unlocking}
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
                listed={visit}
                selection={selection.status !== "none" && selection.id === visit.id ? selection : null}
                onChoose={() => void lock({ status: "asking", id: visit.id }, null)}
                onCancel={() => {
                  setMessage(null);
                  select({ status: "none" });
                }}
                onUnlock={(passphrase) => void unlock(visit.id, passphrase)}
                onLock={() =>
                  void lock({ status: "none" }, { kind: "success", key: "locked" })
                }
                onDelete={() => void remove(visit.id)}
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
    </section>
  );
}

function VisitRow({
  busy,
  language,
  listed,
  selection,
  onChoose,
  onCancel,
  onUnlock,
  onLock,
  onDelete,
  onSessionError,
}: {
  busy: boolean;
  language: Language;
  listed: ListedVisit;
  selection: Exclude<Selection, { status: "none" }> | null;
  onChoose: () => void;
  onCancel: () => void;
  onUnlock: (passphrase: string) => void;
  onLock: () => void;
  onDelete: () => void;
  onSessionError: (error: unknown) => void;
}) {
  const text = messages[language].library;
  const titleId = useId();
  const buttonId = useId();
  const open = selection?.status === "open";

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const [passphrase] = takeSecrets(event.currentTarget, ["passphrase"]);
    onUnlock(passphrase);
  }

  return (
    <li>
      {selection?.status === "open" ? (
        <OpenVisit
          language={language}
          visit={selection.visit}
          onDelete={onDelete}
          onLock={onLock}
          onSessionError={onSessionError}
        />
      ) : (
        <div>
          <h3 id={titleId}>
            {listed.fileDateUnixMs === null
              ? text.unknownDate
              : text.startedAbout(formatTime(listed.fileDateUnixMs, language, "short"))}
          </h3>
          <p className="secondary">
            {listed.audioFiles === 0
              ? text.noAudioFiles
              : text.upTo(clockMs(listed.maxDurationMs))}
          </p>
          {!listed.hasEndFile && <p className="secondary">{text.noEndFile}</p>}
        </div>
      )}
      {!selection && (
        <button
          id={buttonId}
          type="button"
          disabled={busy}
          aria-labelledby={`${buttonId} ${titleId}`}
          onClick={onChoose}
        >
          {text.choose}
        </button>
      )}
      {selection && !open && (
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
              <button type="button" onClick={onCancel}>
                {text.cancel}
              </button>
            </div>
          </fieldset>
        </form>
      )}
    </li>
  );
}

function OpenVisit({
  language,
  visit,
  onDelete,
  onLock,
  onSessionError,
}: {
  language: Language;
  visit: VisitDetails;
  onDelete: () => void;
  onLock: () => void;
  onSessionError: (error: unknown) => void;
}) {
  const text = messages[language].library;
  const recordingText = messages[language].recording;
  const heading = useRef<HTMLHeadingElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const player = useRef<PlayerControls>(null);
  const dialogTitleId = useId();
  const dialogTextId = useId();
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
        onPlayFrom={(positionMs) => player.current?.playFrom(positionMs)}
        onSessionError={onSessionError}
      />

      <div className="actions">
        <button type="button" onClick={onLock}>
          {text.lock}
        </button>
        <button
          type="button"
          className="danger"
          onClick={() => dialog.current?.showModal()}
        >
          {text.delete}
        </button>
      </div>

      <dialog
        ref={dialog}
        className="card"
        aria-labelledby={dialogTitleId}
        aria-describedby={dialogTextId}
      >
        <div>
          <h2 id={dialogTitleId}>{text.deleteTitle}</h2>
          <p id={dialogTextId}>{text.deleteWarning(confirmedAt, length)}</p>
          <div className="actions">
            <button type="button" autoFocus onClick={() => dialog.current?.close()}>
              {text.keep}
            </button>
            <button
              type="button"
              className="danger"
              onClick={() => {
                dialog.current?.close();
                onDelete();
              }}
            >
              {text.confirmDelete}
            </button>
          </div>
        </div>
      </dialog>
    </div>
  );
}
