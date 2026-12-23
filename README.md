# PatientSideScribe

A local, open-source patient-side medical scribe. It records clinic visits with
consent, transcribes them on-device, and turns them into plain-language summaries
the patient can keep.

## The problem

Patients leave appointments with confusing notes, unclear medication changes, and
no written follow-up they can actually read. Clinician-side scribes help
providers, but patients still go home without a clear record of what happened.

## The solution

A desktop app (and eventually mobile) that sits on the **patient's** side:

1. **Records** the visit — after the patient gets the clinician's consent.
2. **Transcribes** the audio on-device using [whisper.cpp](https://github.com/ggerganov/whisper.cpp).
3. **Summarizes** the visit in plain language using a small local LLM, pulling out
   medications, follow-up tasks, and questions for next time.

Everything runs locally. No audio or transcript leaves the device.

## Why local?

HIPAA binds healthcare providers and their vendors, not patients. But sending
health audio to the cloud creates unnecessary risk. Keeping everything on-device
means the patient's recording stays under their control — no accounts, no
uploads, no third-party processing.

## Planned stack

| Layer | Technology |
|---|---|
| Desktop shell | [Tauri v2](https://v2.tauri.app/) |
| Backend | Rust |
| Frontend | React + TypeScript |
| Transcription | whisper.cpp via [whisper-rs](https://codeberg.org/tazz4843/whisper-rs) |
| Summarization | Small local LLM (Phi-4-mini, Llama 3.2, or Gemma 4) |

Built in the same style as [AutoSubs](https://github.com/tmoroney/auto-subs),
a Rust + Tauri app for on-device subtitle generation.

## Recording consent

About a dozen US states require all-party consent to record a conversation. The
app always prompts the patient to get the clinician's verbal OK before recording
starts. The microphone does not activate until the consent flow is complete.

## Status

This project is in early development. See [roadmap.md](roadmap.md) for the
phased plan and [AGENTS.md](AGENTS.md) for contributor and agent guidelines.

**Current phase:** 0 — Project scaffolding.

## Competition and prior art

- **Health Passport** — Android-only recording app.
- **RemiMinder** — Cloud-based.
- **Clinician-side scribes** — Phlox, PrivateScribe, OpenScribe (for providers,
  not patients).

No open-source, fully local, patient-side visit summarizer was found.

## Mobile roadmap

The phone records the visit. Transcription and summarization happen afterward,
on the phone (using smaller models) or on a home computer. Android ships first
(APK on GitHub), iOS comes later. See Phase 7 in [roadmap.md](roadmap.md).

## Contributing

This project does not have application code yet, but contributions to planning,
docs, and early scaffolding are welcome. See [AGENTS.md](AGENTS.md) for the
safety and privacy rules that apply to all contributions.

## License

Not yet chosen. Candidates: MIT, Apache-2.0, GPLv3.
