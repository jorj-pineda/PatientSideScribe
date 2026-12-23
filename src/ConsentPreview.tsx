import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import {
  beginConsentPreview,
  cancelConsentPreview,
  type ConsentError,
  type ConsentPrompt,
  confirmConsentPreview,
  type PreviewReceipt,
  toConsentError,
} from "./consent";
import { type Language, messages } from "./i18n";

type Preview =
  | { status: "idle" }
  | { status: "starting" }
  | { status: "asking"; prompt: ConsentPrompt }
  | { status: "confirming"; prompt: ConsentPrompt }
  | { status: "canceled" }
  | { status: "confirmed"; receipt: PreviewReceipt }
  | { status: "failed"; error: ConsentError };

export function ConsentPreview({ language }: { language: Language }) {
  const text = messages[language].consent;
  const [preview, setPreview] = useState<Preview>({ status: "idle" });
  const openButton = useRef<HTMLButtonElement>(null);
  const headingId = useId();
  const prompt = "prompt" in preview ? preview.prompt : null;

  async function open() {
    if (preview.status === "starting") return;
    setPreview({ status: "starting" });
    try {
      setPreview({ status: "asking", prompt: await beginConsentPreview() });
    } catch (error) {
      setPreview({ status: "failed", error: toConsentError(error) });
    }
  }

  async function confirm(prompt: ConsentPrompt, acknowledged: boolean) {
    setPreview({ status: "confirming", prompt });
    let result: Preview;
    try {
      const receipt = await confirmConsentPreview(prompt, acknowledged);
      result = { status: "confirmed", receipt };
    } catch (error) {
      result = { status: "failed", error: toConsentError(error) };
      // Retrying needs a new prompt, so this one must not stay valid.
      void cancelConsentPreview(prompt).catch(() => {});
    }
    // If the patient canceled while this was running, the cancel stands.
    setPreview((current) =>
      current.status === "confirming" && current.prompt === prompt ? result : current,
    );
  }

  async function cancel(prompt: ConsentPrompt) {
    setPreview({ status: "canceled" });
    try {
      await cancelConsentPreview(prompt);
    } catch (error) {
      setPreview((current) =>
        current.status === "canceled"
          ? { status: "failed", error: toConsentError(error) }
          : current,
      );
    }
  }

  return (
    <section className="card consent" aria-labelledby={headingId}>
      <h2 id={headingId}>{text.heading}</h2>
      <p>{text.about}</p>
      <button ref={openButton} type="button" className="primary" onClick={() => void open()}>
        {text.open}
      </button>
      <div role="status">
        {preview.status === "canceled" && <p className="message">{text.canceled}</p>}
        {preview.status === "confirmed" && (
          <p className="message">
            {text.confirmed(
              formatTime(preview.receipt.confirmedAtUnixMs, language),
              preview.receipt.promptVersion,
            )}
          </p>
        )}
        {preview.status === "failed" && (
          <p className="message error">{text.errors[preview.error]}</p>
        )}
      </div>

      {prompt && (
        <ConsentDialog
          key={prompt.attemptId}
          busy={preview.status === "confirming"}
          language={language}
          onCancel={() => void cancel(prompt)}
          onClosed={() => openButton.current?.focus()}
          onConfirm={(acknowledged) => void confirm(prompt, acknowledged)}
        />
      )}
    </section>
  );
}

/** Mounted once per attempt, so the checkbox always starts empty. */
function ConsentDialog({
  busy,
  language,
  onCancel,
  onClosed,
  onConfirm,
}: {
  busy: boolean;
  language: Language;
  onCancel: () => void;
  onClosed: () => void;
  onConfirm: (acknowledged: boolean) => void;
}) {
  const text = messages[language].consent;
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
    onConfirm(acknowledged);
  }

  return (
    <dialog
      ref={dialog}
      className="card"
      aria-labelledby={titleId}
      aria-describedby={noticeId}
      onCancel={onCancel}
    >
      <form onSubmit={submit}>
        <h2 ref={title} id={titleId} tabIndex={-1}>
          {text.title}
        </h2>
        <p id={noticeId} className="notice">
          <strong>{text.previewTitle}</strong>
          {text.previewNotice}
        </p>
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
        <div className="actions">
          <button type="button" onClick={onCancel}>
            {text.cancel}
          </button>
          <button type="submit" className="primary" disabled={busy || !acknowledged}>
            {text.confirm}
          </button>
        </div>
      </form>
    </dialog>
  );
}

function formatTime(unixMs: number, language: Language) {
  return new Intl.DateTimeFormat(language, { dateStyle: "long", timeStyle: "medium" }).format(
    unixMs,
  );
}
