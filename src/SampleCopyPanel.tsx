import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { type CopyMessage, type CopyTask, type Language, messages } from "./i18n";
import {
  deleteSampleCopy,
  hasSampleCopy,
  reopenSampleCopy,
  saveSampleCopy,
  toCopyError,
} from "./sample-copy";
import type { SampleVisit } from "./visit";

export type SampleCopy =
  | { status: "checking" }
  | { status: "unavailable" }
  | { status: "none" }
  | { status: "saved" }
  | { status: "open"; visit: SampleVisit };

export function SampleCopyPanel({
  copy,
  language,
  onChange,
}: {
  copy: SampleCopy;
  language: Language;
  onChange: (copy: SampleCopy) => void;
}) {
  const text = messages[language].copy;
  const [task, setTask] = useState<CopyTask | null>(null);
  const [message, setMessage] = useState<CopyMessage | null>(null);
  const messageRef = useRef<HTMLParagraphElement>(null);
  const deleteDialog = useRef<HTMLDialogElement>(null);
  const headingId = useId();
  const dialogTitleId = useId();

  // The control that started a task is often gone when it ends.
  useEffect(() => {
    if (message) messageRef.current?.focus();
  }, [message]);

  useEffect(() => {
    void check();
  }, []);

  async function check() {
    try {
      onChange({ status: (await hasSampleCopy()) ? "saved" : "none" });
      setMessage(null);
    } catch (error) {
      onChange({ status: "unavailable" });
      setMessage({ kind: "error", key: toCopyError(error) });
    }
  }

  async function run(
    nextTask: CopyTask,
    work: () => Promise<SampleCopy>,
    success: Extract<CopyMessage, { kind: "success" }>["key"],
  ) {
    setTask(nextTask);
    setMessage(null);
    try {
      onChange(await work());
      setMessage({ kind: "success", key: success });
    } catch (failure) {
      const error = toCopyError(failure);
      if (error === "alreadySaved") onChange({ status: "saved" });
      if (error === "notSaved") onChange({ status: "none" });
      setMessage({ kind: "error", key: error });
    } finally {
      setTask(null);
    }
  }

  function submitSave(event: FormEvent<HTMLFormElement>) {
    const [passphrase, repeated] = takeSecrets(event, ["passphrase", "repeated"]);
    if (passphrase !== repeated) {
      setMessage({ kind: "error", key: "mismatch" });
      return;
    }
    void run(
      "saving",
      async () => {
        await saveSampleCopy(passphrase);
        return { status: "saved" };
      },
      "saved",
    );
  }

  function submitReopen(event: FormEvent<HTMLFormElement>) {
    const [passphrase] = takeSecrets(event, ["passphrase"]);
    void run(
      "opening",
      async () => ({ status: "open", visit: await reopenSampleCopy(passphrase) }),
      "opened",
    );
  }

  function confirmDelete() {
    deleteDialog.current?.close();
    void run(
      "deleting",
      async () => {
        await deleteSampleCopy();
        return { status: "none" };
      },
      "deleted",
    );
  }

  function closeCopy() {
    onChange({ status: "saved" });
    setMessage({ kind: "success", key: "closed" });
  }

  return (
    <section className="card copy" aria-labelledby={headingId}>
      <h2 id={headingId}>{text.heading}</h2>
      <p className="secondary">{text.about}</p>

      <p role="status" className="task">
        {task && text.tasks[task]}
      </p>
      {message && (
        <p ref={messageRef} tabIndex={-1} className={`message ${message.kind}`}>
          {message.kind === "error" ? text.errors[message.key] : text.successes[message.key]}
        </p>
      )}

      {copy.status === "unavailable" && (
        <button type="button" onClick={() => void check()}>
          {text.checkAgain}
        </button>
      )}

      {copy.status === "none" && (
        <form onSubmit={submitSave}>
          <fieldset disabled={task !== null}>
            <p>
              <strong>{text.lossWarning}</strong>
            </p>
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
            <button type="submit">{text.save}</button>
          </fieldset>
        </form>
      )}

      {copy.status === "saved" && (
        <form onSubmit={submitReopen}>
          <fieldset disabled={task !== null}>
            <PassphraseField
              name="passphrase"
              label={text.passphrase}
              autoComplete="current-password"
            />
            <button type="submit">{text.reopen}</button>
          </fieldset>
        </form>
      )}

      {(copy.status === "saved" || copy.status === "open") && (
        <div className="actions">
          {copy.status === "open" && (
            <button type="button" disabled={task !== null} onClick={closeCopy}>
              {text.close}
            </button>
          )}
          <button
            type="button"
            className="danger"
            disabled={task !== null}
            onClick={() => deleteDialog.current?.showModal()}
          >
            {text.delete}
          </button>
        </div>
      )}

      <dialog ref={deleteDialog} className="card" aria-labelledby={dialogTitleId}>
        <div>
          <h2 id={dialogTitleId}>{text.deleteTitle}</h2>
          <p>{text.deleteWarning}</p>
          <div className="actions">
            <button type="button" onClick={() => deleteDialog.current?.close()}>
              {text.keep}
            </button>
            <button type="button" className="danger" onClick={confirmDelete}>
              {text.confirmDelete}
            </button>
          </div>
        </div>
      </dialog>
    </section>
  );
}

function PassphraseField({
  name,
  label,
  hint,
  autoComplete,
}: {
  name: string;
  label: string;
  hint?: string;
  autoComplete: "new-password" | "current-password";
}) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        name={name}
        type="password"
        autoComplete={autoComplete}
        aria-describedby={hint && `${id}-hint`}
      />
      {hint && (
        <p id={`${id}-hint`} className="secondary">
          {hint}
        </p>
      )}
    </div>
  );
}

/** Reads the fields and empties the form, so no passphrase stays on screen. */
function takeSecrets<const Names extends readonly string[]>(
  event: FormEvent<HTMLFormElement>,
  names: Names,
): { [Index in keyof Names]: string } {
  event.preventDefault();
  const form = event.currentTarget;
  const data = new FormData(form);
  form.reset();
  return names.map((name) => String(data.get(name) ?? "")) as {
    [Index in keyof Names]: string;
  };
}
