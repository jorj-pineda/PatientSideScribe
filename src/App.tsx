import { useEffect, useState } from "react";
import { syntheticVisit } from "../fixtures/synthetic-visit";
import icon from "./assets/icon.svg";
import { ConsentPreview } from "./ConsentPreview";
import {
  type Language,
  languageNames,
  languages,
  messages,
  preferredLanguage,
} from "./i18n";
import { type SampleCopy, SampleCopyPanel } from "./SampleCopyPanel";

export function App() {
  const [language, setLanguage] = useState(() => preferredLanguage(navigator.language));
  const [copy, setCopy] = useState<SampleCopy>({ status: "checking" });

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  return (
    <>
      <header className="app-header">
        <div className="brand">
          <img src={icon} alt="" />
          <span translate="no">Patient Side Scribe</span>
        </div>
        <LanguagePicker language={language} onChange={setLanguage} />
      </header>
      <main>
        <ConsentPreview language={language} />
        <VisitView copy={copy} language={language} onCopyChange={setCopy} />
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
  const minutes = Math.floor(seconds / 60);
  const remainder = String(seconds % 60).padStart(2, "0");
  return <time dateTime={`PT${seconds}S`}>{`${minutes}:${remainder}`}</time>;
}

function formatDate(date: string, language: Language) {
  return new Intl.DateTimeFormat(language, { dateStyle: "long", timeZone: "UTC" }).format(
    new Date(date),
  );
}
