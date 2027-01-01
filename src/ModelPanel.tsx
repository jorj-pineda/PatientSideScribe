import { type Dispatch, type SetStateAction, useEffect, useId, useRef } from "react";
import { type Language, messages, type ModelMessage, type ModelTask } from "./i18n";
import {
  cancelModelTask,
  hasModel,
  importModel,
  type ModelKind,
  toModelError,
  verifyModel,
} from "./model";

export type ModelSetup = {
  /** "present" means a file is there. Only a check can tell if it is right. */
  file: "checking" | "unavailable" | "missing" | "present";
  task: ModelTask | null;
  message: ModelMessage | null;
};

function modelText(language: Language, kind: ModelKind) {
  const { model, overlapModel } = messages[language];
  if (kind === "speech") return model;
  return {
    ...model,
    ...overlapModel,
    tasks: { ...model.tasks, ...overlapModel.tasks },
    errors: { ...model.errors, ...overlapModel.errors },
  };
}

/** The app keeps `setup`, because a recording hides this panel mid-task. */
export function ModelPanel({
  language,
  kind,
  setup,
  onChange,
}: {
  language: Language;
  kind: ModelKind;
  setup: ModelSetup;
  onChange: Dispatch<SetStateAction<ModelSetup>>;
}) {
  const text = modelText(language, kind);
  const { file, task, message } = setup;
  const importLabel = file === "missing" ? text.import : text.replace;
  const buttonName = (action: string) => `${action}, ${text.heading}`;
  const panelRef = useRef<HTMLElement>(null);
  const statusRef = useRef<HTMLParagraphElement>(null);
  const headingId = useId();

  // Each step replaces the button that started it. Leave focus alone if the
  // patient has moved on to something else.
  useEffect(() => {
    const focused = document.activeElement;
    if (focused === document.body || panelRef.current?.contains(focused)) {
      statusRef.current?.focus();
    }
  }, [task, message]);

  useEffect(() => {
    void look();
  }, []);

  async function look() {
    try {
      const file = (await hasModel(kind)) ? "present" : "missing";
      onChange((current) => ({ ...current, file }));
    } catch (error) {
      const message: ModelMessage = { kind: "error", key: toModelError(error) };
      onChange((current) => ({ ...current, file: "unavailable", message }));
    }
  }

  function lookAgain() {
    onChange((current) => ({ ...current, message: null }));
    void look();
  }

  async function run(
    task: ModelTask,
    work: (kind: ModelKind) => Promise<void>,
    success: Extract<ModelMessage, { kind: "success" }>["key"],
  ) {
    onChange((current) => ({ ...current, task, message: null }));
    try {
      await work(kind);
      onChange({ file: "present", task: null, message: { kind: "success", key: success } });
    } catch (failure) {
      const key = toModelError(failure);
      onChange((current) => ({
        file: key === "notInstalled" ? "missing" : current.file,
        task: null,
        message: { kind: "error", key },
      }));
    }
  }

  return (
    <section ref={panelRef} className="card panel" aria-labelledby={headingId}>
      <h2 id={headingId}>{text.heading}</h2>
      <p className="secondary">{text.about}</p>

      <div role="status">
        {task && (
          <p ref={statusRef} tabIndex={-1} className="message">
            {text.tasks[task]}
          </p>
        )}
        {message && (
          <p ref={statusRef} tabIndex={-1} className={`message ${message.kind}`}>
            {message.kind === "error" ? text.errors[message.key] : text.successes[message.key]}
          </p>
        )}
        {!task && !message && (file === "missing" || file === "present") && <p>{text[file]}</p>}
      </div>

      <div className="actions">
        {task ? (
          <button
            type="button"
            aria-label={buttonName(text.cancel)}
            onClick={() => void cancelModelTask()}
          >
            {text.cancel}
          </button>
        ) : (
          <>
            {file === "unavailable" && (
              <button
                type="button"
                aria-label={buttonName(text.lookAgain)}
                onClick={lookAgain}
              >
                {text.lookAgain}
              </button>
            )}
            {file === "present" && (
              <button
                type="button"
                aria-label={buttonName(text.verify)}
                onClick={() => void run("verifying", verifyModel, "verified")}
              >
                {text.verify}
              </button>
            )}
            {(file === "missing" || file === "present") && (
              <button
                type="button"
                aria-label={buttonName(importLabel)}
                className={file === "missing" ? "primary" : undefined}
                onClick={() => void run("importing", importModel, "imported")}
              >
                {importLabel}
              </button>
            )}
          </>
        )}
      </div>
    </section>
  );
}
