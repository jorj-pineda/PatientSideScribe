import { useEffect, useState } from "react";
import icon from "./assets/icon.svg";
import {
  type Language,
  languageNames,
  languages,
  locales,
  messages,
  preferredLanguage,
} from "./i18n";
import { LibraryPanel } from "./LibraryPanel";
import { ModelPanel, type ModelSetup } from "./ModelPanel";
import { isActive, recordingStatus, type RecordingStatus } from "./recording";
import { RecordingPanel } from "./RecordingPanel";
import { useLibraryStatus } from "./useLibraryStatus";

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

const uncheckedModel: ModelSetup = { file: "checking", task: null, message: null };

export function App() {
  const [language, setLanguage] = useState(initialLanguage);
  const [model, setModel] = useState(uncheckedModel);
  const [overlapModel, setOverlapModel] = useState(uncheckedModel);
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
    document.documentElement.lang = locales[language];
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

  // `RecordingPanel` has the main heading while it records.
  const Name = active ? "span" : "h1";

  return (
    <>
      <header className="app-header">
        <div className="brand">
          <img src={icon} alt="" />
          <Name translate="no">Patient Side Scribe</Name>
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
              canCheckOverlap={overlapModel.file === "present"}
              onChanged={library.refresh}
            />
            <ModelPanel language={language} kind="speech" setup={model} onChange={setModel} />
            <ModelPanel
              language={language}
              kind="overlap"
              setup={overlapModel}
              onChange={setOverlapModel}
            />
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
        <label key={option} lang={locales[option]}>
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
