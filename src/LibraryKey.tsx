import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { type KeyMessage, type KeyTask, type Language, messages } from "./i18n";
import {
  beginLibrarySetup,
  cancelLibrarySetup,
  finishLibrarySetup,
  type KeyState,
  lockLibrary,
  resetLibraryPassphrase,
  toKeyError,
  unlockLibrary,
} from "./library";
import { PassphraseField, takeSecrets } from "./PassphraseField";
import type { LibraryStatus } from "./useLibraryStatus";

/** Rust forgets the setup and its code when either ends. */
type Setup = { code: string; written: boolean };

const canUnlock: readonly KeyState[] = ["ready", "readOnly"];

/** Sets up, unlocks, locks, and recovers the library. */
export function LibraryKey({
  language,
  status,
  onChanged,
}: {
  language: Language;
  status: LibraryStatus;
  onChanged: () => Promise<void>;
}) {
  const text = messages[language].key;
  const [setup, setSetup] = useState<Setup | null>(null);
  const [resetting, setResetting] = useState(false);
  const [task, setTask] = useState<KeyTask | null>(null);
  const [message, setMessage] = useState<KeyMessage | null>(null);
  const partRef = useRef<HTMLDivElement>(null);
  const messageRef = useRef<HTMLParagraphElement>(null);
  const forgotButton = useRef<HTMLButtonElement>(null);
  const restoreForgotFocus = useRef(false);
  const wasUnlocked = useRef(false);
  const view = status.state === "known" ? status.view : null;
  const keyState = view?.keyState;
  const unlocked = view?.unlocked === true;
  const busy = task !== null;

  // The control that started a task is often gone when it ends.
  useEffect(() => {
    const focused = document.activeElement;
    if (!message || (focused !== document.body && !partRef.current?.contains(focused))) return;
    messageRef.current?.focus();
  }, [message]);

  useEffect(() => {
    if (resetting || !restoreForgotFocus.current) return;
    restoreForgotFocus.current = false;
    forgotButton.current?.focus();
  }, [resetting]);

  useEffect(() => {
    if (!view) return;
    if (wasUnlocked.current && !unlocked) {
      setMessage((current) =>
        current?.key === "locked" ? current : { kind: "success", key: "lockedItself" },
      );
    }
    wasUnlocked.current = unlocked;
  }, [view, unlocked]);

  // Another copy of the app, or a setup cut short, can change what is needed.
  useEffect(() => {
    if (!setup || keyState === undefined || keyState === "none") return;
    setSetup(null);
    void cancelLibrarySetup().catch(() => {});
  }, [keyState, setup]);

  async function run(next: KeyTask, work: () => Promise<KeyMessage | null>) {
    setTask(next);
    setMessage(null);
    let result: KeyMessage | null;
    try {
      result = await work();
    } catch (error) {
      result = { kind: "error", key: toKeyError(error) };
    }
    await onChanged();
    setMessage(result);
    setTask(null);
  }

  /** `null` after showing why, if the two do not match. */
  function takeNewPassphrase(form: HTMLFormElement) {
    const [passphrase, repeated] = takeSecrets(form, ["passphrase", "repeated"]);
    if (passphrase === repeated) return passphrase;
    setMessage({ kind: "error", key: "mismatch" });
    return null;
  }

  function submitSetup(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const passphrase = takeNewPassphrase(event.currentTarget);
    if (passphrase === null) return;
    void run("starting", async () => {
      setSetup({ code: await beginLibrarySetup(passphrase), written: false });
      return null;
    });
  }

  function submitCode(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const typed = codeIn(event.currentTarget);
    void run("creating", async () => {
      try {
        await finishLibrarySetup(typed);
        setSetup(null);
        return { kind: "success", key: "created" };
      } catch (error) {
        const key = toKeyError(error);
        if (key === "noSetup") setSetup(null);
        // The files are in place, so this setup has nothing left to do.
        return { kind: "error", key: key === "notConfirmed" ? "setupNotConfirmed" : key };
      }
    });
  }

  function cancelSetup() {
    setSetup(null);
    setMessage({ kind: "success", key: "setupCanceled" });
    void cancelLibrarySetup().catch(() => {});
  }

  function submitUnlock(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const [passphrase] = takeSecrets(event.currentTarget, ["passphrase"]);
    void run("unlocking", async () => {
      await unlockLibrary(passphrase);
      return { kind: "success", key: "unlocked" };
    });
  }

  function submitReset(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const code = codeIn(event.currentTarget);
    const passphrase = takeNewPassphrase(event.currentTarget);
    if (passphrase === null) return;
    void run("resetting", async () => {
      await resetLibraryPassphrase(code, passphrase);
      setResetting(false);
      return { kind: "success", key: "reset" };
    });
  }

  function lock() {
    void run("locking", async () => {
      await lockLibrary();
      return { kind: "success", key: "locked" };
    });
  }

  const problem =
    status.state === "failed"
      ? text.errors[status.error]
      : keyState && keyState !== "none" && keyState !== "ready"
        ? text.states[keyState]
        : null;

  return (
    <div ref={partRef} className="library-key">
      <p role="status" className="task">
        {task && text.tasks[task]}
      </p>
      <div role="status">
        {message && (
          <p ref={messageRef} tabIndex={-1} className={`message ${message.kind}`}>
            {message.kind === "error" ? text.errors[message.key] : text.successes[message.key]}
          </p>
        )}
      </div>
      {problem && <p className="message error">{problem}</p>}

      {keyState === "none" && !setup && (
        <form onSubmit={submitSetup}>
          <fieldset disabled={busy}>
            <h3>{text.setupTitle}</h3>
            <p>{text.setupAbout}</p>
            <NewPassphraseFields language={language} />
            <button type="submit" className="primary">
              {text.showCode}
            </button>
          </fieldset>
        </form>
      )}
      {keyState === "none" && setup && !setup.written && (
        <WriteDown
          code={setup.code}
          language={language}
          onCancel={cancelSetup}
          onWritten={() => {
            setMessage(null);
            setSetup({ ...setup, written: true });
          }}
        />
      )}
      {keyState === "none" && setup?.written && (
        <form onSubmit={submitCode}>
          <fieldset disabled={busy}>
            <h3>{text.checkTitle}</h3>
            <CodeField autoFocus language={language} />
            <div className="actions">
              <button type="submit" className="primary">
                {text.finish}
              </button>
              <button type="button" onClick={() => setSetup({ ...setup, written: false })}>
                {text.showAgain}
              </button>
              <button type="button" onClick={cancelSetup}>
                {text.cancelSetup}
              </button>
            </div>
          </fieldset>
        </form>
      )}

      {unlocked && (
        <>
          <p>{text.unlockedAbout}</p>
          <button type="button" disabled={busy} onClick={lock}>
            {text.lock}
          </button>
        </>
      )}
      {!unlocked && !resetting && keyState && canUnlock.includes(keyState) && (
        <form onSubmit={submitUnlock}>
          <fieldset disabled={busy}>
            <h3>{text.unlockTitle}</h3>
            <PassphraseField
              name="passphrase"
              label={text.passphrase}
              autoComplete="current-password"
            />
            <div className="actions">
              <button type="submit" className="primary">
                {text.unlock}
              </button>
              {keyState === "ready" && (
                <button
                  ref={forgotButton}
                  type="button"
                  onClick={() => {
                    setMessage(null);
                    setResetting(true);
                  }}
                >
                  {text.forgot}
                </button>
              )}
            </div>
          </fieldset>
        </form>
      )}
      {!unlocked && (keyState === "repairable" || (keyState === "ready" && resetting)) && (
        <form onSubmit={submitReset}>
          <fieldset disabled={busy}>
            <h3>{text.resetTitle}</h3>
            <p>{text.resetAbout}</p>
            <CodeField autoFocus={resetting} language={language} />
            <NewPassphraseFields language={language} />
            <div className="actions">
              <button type="submit" className="primary">
                {text.reset}
              </button>
              {keyState === "ready" && (
                <button
                  type="button"
                  onClick={() => {
                    restoreForgotFocus.current = true;
                    setMessage(null);
                    setResetting(false);
                  }}
                >
                  {text.cancel}
                </button>
              )}
            </div>
          </fieldset>
        </form>
      )}
    </div>
  );
}

function WriteDown({
  code,
  language,
  onCancel,
  onWritten,
}: {
  code: string;
  language: Language;
  onCancel: () => void;
  onWritten: () => void;
}) {
  const text = messages[language].key;
  const heading = useRef<HTMLHeadingElement>(null);
  const codeId = useId();

  useEffect(() => heading.current?.focus(), []);

  return (
    <div className="write-down">
      <h3 ref={heading} tabIndex={-1}>
        {text.codeTitle}
      </h3>
      <p>{text.codeAbout}</p>
      <p className="message error">
        <strong>{text.lossWarning}</strong>
      </p>
      <p id={codeId} className="secondary">
        {text.code}
      </p>
      <output className="recovery-code" aria-labelledby={codeId} translate="no">
        {code.split("-").map((group, index, { length }) => (
          <span key={index}>
            {group}
            {index < length - 1 && "-"}
          </span>
        ))}
      </output>
      <div className="actions">
        <button type="button" className="primary" onClick={onWritten}>
          {text.written}
        </button>
        <button type="button" onClick={onCancel}>
          {text.cancelSetup}
        </button>
      </div>
    </div>
  );
}

function NewPassphraseFields({ language }: { language: Language }) {
  const text = messages[language].key;
  return (
    <>
      <PassphraseField
        name="passphrase"
        label={text.newPassphrase}
        hint={text.passphraseHint}
        autoComplete="new-password"
      />
      <PassphraseField
        name="repeated"
        label={text.repeatPassphrase}
        autoComplete="new-password"
      />
    </>
  );
}

/** Readable, so the patient can compare it with the paper. */
function CodeField({ language, autoFocus }: { language: Language; autoFocus: boolean }) {
  const text = messages[language].key;
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{text.code}</label>
      <input
        id={id}
        name="code"
        type="text"
        className="code"
        autoCapitalize="characters"
        autoComplete="off"
        autoCorrect="off"
        autoFocus={autoFocus}
        spellCheck={false}
        aria-describedby={`${id}-hint`}
      />
      <p id={`${id}-hint`} className="secondary">
        {text.codeHint}
      </p>
    </div>
  );
}

/** Stays in the field, so a typing mistake can be corrected. */
const codeIn = (form: HTMLFormElement) => String(new FormData(form).get("code") ?? "");
