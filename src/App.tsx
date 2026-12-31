import { useEffect, useState } from "react";
import { syntheticVisit } from "../fixtures/synthetic-visit";
import icon from "./assets/icon.svg";
import {
  type Language,
  languageNames,
  languages,
  messages,
  preferredLanguage,
} from "./i18n";
import { LibraryPanel } from "./LibraryPanel";
import { ModelPanel, type ModelSetup } from "./ModelPanel";
import { isActive, recordingStatus, type RecordingStatus } from "./recording";
import { RecordingPanel } from "./RecordingPanel";
import { type SampleCopy, SampleCopyPanel } from "./SampleCopyPanel";
import { useLibraryStatus } from "./useLibraryStatus";
import { clock } from "./visit";

const languageKey = "language";

function initialLanguage(): Language {
  try {
    const saved = localStorage.getItem(languageKey);
    if (saved === "en" || saved === "es") return saved;
  } catch {
    // The webview can deny access to storage.
  }
  return preferredLanguage(navigator.language);
}

export function App() {
  const [language, setLanguage] = useState(initialLanguage);
  const [copy, setCopy] = useState<SampleCopy>({ status: "checking" });
  const [model, setModel] = useState<ModelSetup>({
    file: "checking",
    task: null,
    message: null,
  });
  const [recording, setRecording] = useState<RecordingStatus>({ phase: "idle" });
  const active = isActive(recording);
  const library = useLibraryStatus(active);
  const canRecord =
    library.status.state === "checking" ||
    (library.status.state === "known" && library.status.view.keyState === "ready");

  function chooseLanguage(next: Language) {
    setLanguage(next);
    try {
      localStorage.setItem(languageKey, next);
    } catch {
      // Keep the selection for this session if storage is unavailable.
    }
  }

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  // Show Stop immediately after Rust accepts Start. A failed status read
  // must not leave capture running behind the idle screen.
  useEffect(() => {
    let disposed = false;
    let timer: number | undefined;
    async function refresh() {
      try {
        const status = await recordingStatus();
        if (disposed) return;
        setRecording(status);
        if (!isActive(status)) return;
      } catch {
        // Keep Stop available and retry.
      }
      if (!disposed) timer = window.setTimeout(refresh, 200);
    }
    void refresh();
    return () => {
      disposed = true;
      window.clearTimeout(timer);
    };
  }, [active]);

  return (
    <>
      <header className="app-header">
        <div className="brand">
          <img src={icon} alt="" />
          <span translate="no">Patient Side Scribe</span>
        </div>
        <LanguagePicker language={language} onChange={chooseLanguage} />
      </header>
      <main>
        <RecordingPanel
          canRecord={canRecord}
          language={language}
          recording={recording}
          onStarted={() => setRecording({ phase: "starting" })}
        />
        {/* A dialog in any of these could cover the stop button. */}
        {!active && (
          <>
            <LibraryPanel
              language={language}
              status={library.status}
              onChanged={library.refresh}
            />
            <ModelPanel language={language} setup={model} onChange={setModel} />
            <VisitView copy={copy} language={language} onCopyChange={setCopy} />
          </>
        )}
      </main>
    </>
  );
}

function LanguagePicker({
  language,
  onChange,
}: {
  language: Language;
  onChange: (language: Language) => void;
}) {
  return (
    <fieldset className="language-picker">
      <legend className="visually-hidden">{messages[language].language}</legend>
      {languages.map((option) => (
        <label key={option} lang={option}>
          <input
            type="radio"
            name="language"
            value={option}
            checked={option === language}
            onChange={() => onChange(option)}
          />
          <span>{languageNames[option]}</span>
        </label>
      ))}
    </fieldset>
  );
}

function VisitView({
  copy,
  language,
  onCopyChange,
}: {
  copy: SampleCopy;
  language: Language;
  onCopyChange: (copy: SampleCopy) => void;
}) {
  const text = messages[language];
  const visit = copy.status === "open" ? copy.visit : syntheticVisit;

  return (
    <>
      <h1>{visit.title[language]}</h1>
      <p className="notice">
        <strong>{text.sampleTitle}</strong>
        {text.sampleNotice}{" "}
        {copy.status === "open" ? text.showingCopy : text.showingBundled}
      </p>

      <SampleCopyPanel copy={copy} language={language} onChange={onCopyChange} />

      <dl className="card details">
        <div>
          <dt>{text.date}</dt>
          <dd>
            <time dateTime={visit.date}>{formatDate(visit.date, language)}</time>
          </dd>
        </div>
        <div>
          <dt>{text.clinician}</dt>
          <dd>{visit.clinicianName[language]}</dd>
        </div>
        <div>
          <dt>{text.length}</dt>
          <dd>
            <Timestamp seconds={visit.durationSeconds} />
          </dd>
        </div>
      </dl>

      <section aria-labelledby="transcript-heading">
        <h2 id="transcript-heading">{text.transcript}</h2>
        <p className="secondary">{text.transcriptNote}</p>
        <ol className="card transcript">
          {visit.segments.map((segment) => (
            <li key={segment.startSeconds}>
              <Timestamp seconds={segment.startSeconds} />
              <div>
                <p className={`speaker ${segment.speaker}`}>
                  {text.speakers[segment.speaker]}
                </p>
                <p>{segment.text[language]}</p>
              </div>
            </li>
          ))}
        </ol>
      </section>
    </>
  );
}

function Timestamp({ seconds }: { seconds: number }) {
  return <time dateTime={`PT${seconds}S`}>{clock(seconds)}</time>;
}

function formatDate(date: string, language: Language) {
  return new Intl.DateTimeFormat(language, { dateStyle: "long", timeZone: "UTC" }).format(
    new Date(date),
  );
}
