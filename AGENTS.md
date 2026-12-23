# PatientSideScribe — Agent & contributor guide

## What this project is

PatientSideScribe is a local, open-source patient-side medical scribe. It records
clinic visits (with consent), transcribes them on-device, and turns them into
plain-language summaries the patient can keep. The app is for **patients**, not
clinicians — it gives them a usable record of what happened in the visit.

See [roadmap.md](roadmap.md) for the phased development plan.

## Product and design

Use **Patient Side Scribe** in the app and **PatientSideScribe** for the repository.
Keep the app free. Donations and GitHub Sponsors are optional.
Combine Apple Health's readable hierarchy with the recording-first simplicity
of Voice Memos. Use large controls, scalable text, keyboard navigation,
visible focus, and light and dark themes. Keep recording status unambiguous.

## Core principles

1. **Fully on-device.** No audio, transcript, or summary ever leaves the device
   for processing. There are no cloud calls for transcription or summarization.
2. **Open source.** Use Apache-2.0 for the application. Ship open-source
   software and open-source default models. Check each model's license and
   redistribution terms. Allow patients to import other compatible models
   locally under their own terms. Label these separately from tested defaults.
3. **Patient-owned.** The patient controls recording, storage, and deletion.
4. **Honest output.** Summaries must be tied to what the transcript actually says.

## Planned stack

| Layer | Technology | Notes |
|---|---|---|
| Shell | Tauri v2 | Target macOS, Windows, Android, and iPhone in parallel. Linux is secondary. |
| Backend | Rust | Own consent, recording, visit state, file access, and inference. Isolate platform-specific adapters. |
| Frontend | React + TypeScript | Bundle assets locally. Request actions through narrow commands and display progress events. |
| Transcription | whisper.cpp via whisper-rs | Process saved audio after recording. Preserve timestamps for playback. |
| Summarization | Evaluate llama.cpp with GGUF | Select models using synthetic evaluations. Validate structured output and source references. |

Target 8 GB of desktop RAM with optional larger models for 16 GB machines.
Measure phone limits separately. Run inference jobs off the UI thread and
release transcription model memory before loading the summarizer.

Phones must complete every supported workflow on-device without a desktop.
Support English and Spanish from the MVP onward, including consent, settings,
errors, transcription, and all subsequent patient-facing features.

## Visit storage and recovery

- Use one patient-controlled local folder per visit as the authoritative record.
  Use opaque IDs in paths. Version metadata, transcript, and summary formats.
- Write audio incrementally. Preserve completed stages on cancellation or
  failure. Mark summaries stale if the source transcript changes.
- Treat the optional SQLite search index as sensitive and rebuildable. Remove
  deleted visits from the index, temporary files, and managed storage.
- Avoid synced locations by default. Document platform backup behavior and
  warn about external copies. Enable application-level encryption by default
  for audio, metadata, notes, bookmarks, transcripts, translations, summaries,
  saved questions and answers, and the index. Protect temporary files too.
- Assign visits to one profile in the MVP. Later, support separate patient
  profiles for caregivers. Scope search, answers, exports, and deletion to
  the selected profile.
- Keep audio by default. Allow configurable retention. When audio expires,
  preserve the transcript and mark playback unavailable. Never remove a
  source file outside the library when deleting an imported recording.
- Require explicit patient action for sharing or exporting text, PDFs,
  transcripts, original audio, and encrypted backup or transfer archives.
  Explain which copies may be unencrypted before export.

## Recording consent

Enforce these rules on every platform.

- Display a clear consent screen **before** recording begins.
- Prompt the patient to get verbal permission from everyone present.
- Let the patient confirm that consent was given.
- Enforce fresh confirmation in Rust before opening any microphone stream,
  including input meters. OS permissions alone cannot authorize recording.
- Continue active recording through screen lock and app switching. Show a
  persistent indicator and stop control where supported. If capture actually
  stops, report the gap and require fresh confirmation before restarting.
- For existing audio, require acknowledgment of recording consent before
  import. Store the acknowledgment separately from in-app recording consent.
  Importing a file must never open the microphone.
- Store the acknowledgment time and prompt version alongside the recording metadata.

Do not attempt to determine the user's jurisdiction automatically. Present the
consent prompt every time and let the user decide.

## Safety rules — health-app output

Summaries touch a patient's understanding of their care. Every contributor and
agent must follow these rules:

1. **No hallucinated medical content.** The summary must not invent medications,
   dosages, diagnoses, or instructions that are not in the transcript.
2. **Tie output to the transcript.** If the model is uncertain, it must say so
   rather than guess. Link each claim to supporting transcript segments
   and let the patient play the corresponding audio. Check negation and
   medication changes. Valid JSON alone cannot establish accuracy.
3. **Structured sections.** Summaries should extract, when present:
   - Medications mentioned (name, dosage, frequency — only as stated)
   - Action items / follow-up tasks
   - Questions for the next visit
4. **Disclaimer.** Every summary view and export must display:
   > This summary was generated by a local AI model. It is not medical advice.
   > Review it against your own understanding and ask your provider about
   > anything that seems wrong.
5. **No diagnosis or treatment suggestions.** The app summarizes; it does not
   advise.

## Notes, translation, and questions

- Keep notes made before, during, or after visits separate from transcript
  evidence. Anchor bookmarks to timestamps. Never attribute notes to a clinician.
- Label English-to-Spanish and Spanish-to-English translations of transcripts
  and summaries. Preserve originals and source links. Include the required
  disclaimer and its reviewed Spanish translation on Spanish summaries.
- Answer questions about one visit first, then across visits in the same
  profile. Cite original transcript passages by visit and timestamp. State
  when evidence is missing or conflicting. Never offer medical advice.

## Privacy rules for development

- **Never commit real patient audio, transcripts, or PHI** to this repository,
  in any branch, including test branches.
- Use **synthetic fixtures only** for tests and demos. Create obviously fake
  visit transcripts with placeholder names and fictional conditions.
- Do not add analytics, telemetry, remote assets, or automatic crash uploads.
  Keep visit content and sensitive paths out of logs and diagnostics.
- Limit networking to explicit model downloads. Isolate downloads from visit
  data, verify catalog checksums, and support offline model imports. Never
  fall back to cloud inference or automatic device transfers.
- Test for outbound connections during synthetic visits on each release target.
  Audit native code as well as webview permissions.
- Audio files, transcripts, and summaries must be stored in a user-controlled
  local directory, not in app-internal storage the user cannot find.
- The `.gitignore` must exclude common audio formats (`*.wav`, `*.mp3`, `*.ogg`,
  `*.m4a`, `*.webm`), transcript files, and any `fixtures/real/` directory.

## Building and testing

Run from the repository root with the platform prerequisites in [README.md](README.md).

```bash
npm ci
npm run dev
```

Run these checks before review.

```bash
npm run build:web
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Choose acceleration backends after testing each platform. Document the
actual feature flags and mobile build commands when scaffolding exists.

## Code style

- **Rust:** Follow standard `rustfmt` and `clippy` defaults. Propagate errors
  as `Result`; do not `unwrap()` in library code.
- **TypeScript/React:** Use TypeScript strict mode. Prefer named exports.
- **Commits:** One logical change per commit, imperative-mood message
  (e.g., "Add consent prompt screen"). Keep PRs focused — one feature or fix.
- **Agent-assisted work:** Commit only when explicitly authorized. Keep Jorge
  Pineda as the sole author of those commits. Do not add agent co-author
  trailers. Disclose LLM assistance in the pull request description.
- **PR expectations:** Describe what the PR does and why. Include test evidence
  (output, screenshot, or synthetic-fixture diff) for any behavior change.
  Every PR should pass `cargo clippy`, `cargo test`, and `npm run build:web`
  before review.

## Directory layout (planned)

```text
PatientSideScribe/
├── src/                    React frontend (Tauri webview)
│   ├── components/
│   ├── contexts/
│   └── App.tsx
├── src-tauri/
│   ├── src/                Rust backend (Tauri commands)
│   ├── Cargo.toml
│   └── tauri.conf.json
├── fixtures/               Synthetic test data only
├── AGENTS.md               This file
├── roadmap.md              Development plan
├── README.md               Project overview
├── CONTRIBUTING.md          (future) Contribution setup guide
└── LICENSE                 Apache-2.0
```

## What to read next

- [roadmap.md](roadmap.md) — phased plan from empty repo to release.
- [README.md](README.md) — project overview shown on GitHub.
