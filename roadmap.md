# PatientSideScribe — Development roadmap

A phased plan from empty repo to a released desktop app and eventually mobile.
Designed for a solo open-source maintainer working incrementally.

---

## Phase 0: Project scaffolding

Set up the repository and tooling so that code can be written and built.

- [x] Create the GitHub repository
- [x] Write AGENTS.md, roadmap.md, README.md
- [ ] Choose and add a license (MIT, Apache-2.0, or GPLv3 — see open decisions below)
- [ ] Scaffold a Tauri v2 project (`npm create tauri-app@latest`)
- [ ] Set up the Rust workspace: `src-tauri/Cargo.toml` with platform feature flags (following the AutoSubs pattern)
- [ ] Add `.gitignore` covering `node_modules/`, `target/`, audio files, transcript files, and `fixtures/real/`
- [ ] Add CI: a GitHub Actions workflow that runs `cargo clippy`, `cargo test`, and `npm run build:web` on push
- [ ] Create a `fixtures/` directory with a synthetic sample transcript for testing

**Done when:** `npm run dev` opens an empty Tauri window, CI is green, and the repo has a license.

---

## Phase 1: Audio capture and consent flow

Record audio from the system microphone, gated behind a consent prompt.

- [ ] Build the consent screen UI (React): explanation text, checkbox or button to confirm clinician consent, "Start recording" button
- [ ] Implement the Tauri command for microphone access (Rust, using `cpal` or similar)
- [ ] Wire the consent flow: microphone does not activate until the user completes the consent prompt
- [ ] Record audio to a local WAV file in a user-visible directory
- [ ] Add stop-recording button with elapsed time display
- [ ] Store consent acknowledgment as metadata alongside the recording
- [ ] Write a synthetic-audio integration test (record silence, verify file is created)
- [ ] Test on at least one platform (macOS or Linux)

**Done when:** The app records a WAV file after the user completes the consent flow, and the recording can be played back from the file system.

---

## Phase 2: Local transcription

Transcribe recorded audio on-device using whisper.cpp.

- [ ] Add `whisper-rs` to the Rust workspace
- [ ] Implement model download and management (download a small model on first use, store in a known location)
- [ ] Build the transcription Tauri command: takes a WAV path, returns timestamped text
- [ ] Add a progress indicator in the UI (Tauri events for progress updates)
- [ ] Display the transcript in a scrollable view after transcription completes
- [ ] Allow the user to re-transcribe with a different model size
- [ ] Test with synthetic audio fixtures (text-to-speech generated WAVs)
- [ ] Benchmark transcription time on consumer hardware (target: real-time or faster for `tiny`/`base` models)

**Done when:** A recorded visit can be transcribed locally and the transcript is shown in the app.

---

## Phase 3: Local summarization with structured output

Summarize the transcript into plain-language sections using a small local LLM.

- [ ] Choose and integrate an inference runtime (llama.cpp via Rust bindings, or ONNX Runtime)
- [ ] Add model download and management for the summarization model
- [ ] Design the prompt template to extract structured sections:
  - Visit summary (plain-language paragraph)
  - Medications mentioned (name, dosage, frequency — only as stated in transcript)
  - Action items / follow-up tasks
  - Questions for the next visit
- [ ] Implement the summarization Tauri command: takes transcript text, returns structured JSON
- [ ] Build the summary UI: collapsible sections for each category
- [ ] Add the safety disclaimer to every summary view
- [ ] Validate against synthetic transcripts: check that the model does not hallucinate medications or instructions not present in the input
- [ ] Add a "flag inaccuracy" button so the user can mark sections that seem wrong
- [ ] Benchmark summarization time and memory usage on consumer hardware

**Done when:** A transcribed visit produces a structured summary with the safety disclaimer, and synthetic-transcript tests show no hallucinated medications.

---

## Phase 4: Storage and review UI

Let the user store, browse, search, and re-read past visit summaries.

- [ ] Design a local storage format (SQLite via `rusqlite`, or flat JSON files in a known directory)
- [ ] Store each visit as a record: date, provider name (optional, user-entered), audio path, transcript, summary, consent metadata
- [ ] Build the visit list UI: date, provider, one-line preview
- [ ] Build the visit detail view: full transcript, full summary with structured sections
- [ ] Add search / filter (by date range, keyword in transcript or summary)
- [ ] Add delete: remove a visit and its audio, transcript, and summary from disk
- [ ] Add export: save summary as a text or PDF file
- [ ] Ensure all data is in a user-visible directory the user can back up or delete manually

**Done when:** The user can record multiple visits, browse them, read past summaries, and delete recordings.

---

## Phase 5: Privacy and security hardening

Review the full pipeline for privacy and validate with synthetic test visits.

- [ ] Audit every Tauri capability and permission: remove anything unused
- [ ] Confirm no network calls leave the app during recording, transcription, or summarization (packet-capture test or Tauri CSP lockdown)
- [ ] Run a batch of synthetic visits end-to-end and review every summary for hallucinated content
- [ ] Add a CI check that the binary makes no outbound network connections during a test run
- [ ] Add a contributor guide (CONTRIBUTING.md) covering the synthetic-data-only policy
- [ ] Write threat-model notes: what the app protects against (cloud leaks, unintended recording) and what it does not (physical device theft, OS-level keyloggers)
- [ ] Get at least one external review of the consent flow and disclaimer text

**Done when:** A documented audit confirms no data leaves the device, synthetic-visit tests pass, and the contributor guide is in place.

---

## Phase 6: Packaging and release (desktop)

Ship installable builds for macOS, Windows, and Linux.

- [ ] Set up GitHub Actions release workflow (Tauri's `tauri-action` for cross-platform builds)
- [ ] Build and test installers: `.dmg` / `.pkg` for macOS, `.exe` / `.msi` for Windows, `.deb` / `.rpm` / `.AppImage` for Linux
- [ ] Write a user-facing README with download links, screenshots, and quick-start instructions
- [ ] Add a CHANGELOG.md
- [ ] Tag the first release (`v0.1.0`)
- [ ] Set up Dependabot or Renovate for dependency updates
- [ ] Add code-signing if feasible (macOS notarization, Windows Authenticode) — may require a paid certificate, so mark as stretch

**Done when:** A user can download an installer from GitHub Releases, install the app, and use it without a development environment.

---

## Phase 7: Mobile

Bring the app to phones, starting with Android.

- [ ] Evaluate Tauri mobile targets vs. a progressive web app (PWA) added to the home screen
- [ ] Decide the mobile processing model: record on phone, transcribe/summarize on phone (small models) or transfer to a home computer
- [ ] Set up an Android build using Tauri's mobile support or a standalone approach
- [ ] Test whisper.cpp small/tiny models on Android (target devices: mid-range phones, ~4 GB RAM)
- [ ] Ship an Android APK on GitHub Releases (sideload or F-Droid first, before Google Play)
- [ ] Test summarization model on Android — if too slow, default to record-only mode with desktop sync
- [ ] iOS: evaluate once Android is stable; requires Apple Developer Program ($99/year)
- [ ] iOS: build, test, and submit to TestFlight

**Done when:** An Android user can install the app from GitHub, record a visit, and get a summary (on-device or after syncing to desktop).

---

## Open decisions

These are choices that should be made before or during the relevant phase:

| Decision | Phase | Notes |
|---|---|---|
| **License** | 0 | AutoSubs uses MIT. GPLv3 would ensure derivative works stay open. Apache-2.0 is another option. |
| **Summarization model** | 3 | Candidates: Phi-4-mini (~2.4 GB), Llama 3.2 1B/3B, Gemma 4. Trade-off is size vs. quality. |
| **Inference runtime** | 3 | llama.cpp (via llama-cpp-rs) or ONNX Runtime. llama.cpp has broader GGUF model support. |
| **Local storage format** | 4 | SQLite (single file, queryable) vs. flat JSON files (simpler, user-visible). |
| **Mobile processing model** | 7 | Transcribe on phone vs. record-only with desktop sync. Depends on model size vs. phone capability. |
| **Code signing** | 6 | Requires paid certificates for macOS and Windows. Can be deferred. |

---

## Timeline expectations

This roadmap is designed for a solo maintainer. Each phase is a complete,
usable increment — the app is valuable after Phase 2 (recording + transcript)
even before summarization is added. Phases are meant to be worked sequentially,
but some overlap is natural (e.g., starting Phase 3 research while finishing
Phase 2).
