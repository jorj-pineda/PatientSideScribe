# Patient Side Scribe

Patient Side Scribe is a free, open-source app for patients who want to remember
what happened at a medical appointment. The goal is to let you look up a follow-up
task and replay the moment it came up.

**Status: design and setup, Phase 0.** The desktop preview shows one fictional
visit in English and Spanish. It can save, reopen, and delete one encrypted copy
of that visit. It also previews the consent prompt. It cannot record, play audio,
or save real visits.
We're targeting macOS, Windows, Android, and iPhone. Release dates and device requirements are open.
The first release will support one patient profile, with the interface,
consent prompts, and transcription available in English and Spanish.
Phones will work independently, without a computer.

## Run the development build

Install Node.js 22.12 or newer, stable Rust, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.
From the PatientSideScribe repository root, run `npm ci` and then `npm run dev`.
Use the language control to review the sample in English and Spanish.

## Try the consent preview

1. Select **Preview consent prompt**. The prompt tells you to ask everyone out
   loud, including your clinician, and suggests what to say.
2. Check the box and select **Confirm everyone agreed**. To refuse, select
   **Do not record** or press Escape.
3. Open the prompt again. The box is empty every time.

The preview does not record, use the microphone, or save your answer. Rust accepts
each prompt once and rejects canceled, replaced, and reused prompts. A successful
preview shows the time and prompt version until you open the prompt again or quit.
It cannot authorize a recording. The planned recorder still has to be connected
to this check. The wording has not had external review.

## Try the encrypted sample copy

1. Under **Encrypted copy**, type a passphrase of at least 12 characters twice
   and select **Save encrypted copy**.
2. Quit and restart the app. Type the passphrase and select **Reopen copy**.
3. Select **Close copy** to return to the bundled sample, or **Delete copy…**
   to remove the file.

You need the passphrase to reopen the copy. You can still delete it.
The app does not store the passphrase and has no recovery method yet.

The copy is one file, `visit.age`, in a folder named with a fixed ID under
`Patient Side Scribe/visits` in your home folder. The app creates the folder
there because sync services often include Desktop and Documents. Backup software
may still copy it. The app checks for links and refuses to overwrite an existing file.
Deletion targets the fixed sample path, so keep other files out of that slot.

The [age](https://github.com/str4d/rage) library encrypts the file with your
passphrase. Its authors label it beta. This file format is a trial for the
fictional visit only. Copies must match the bundled sample. Real visits will use a different format.

## How a visit will work

1. Ask everyone present for permission to record. Confirm consent in the app
   before starting the microphone. The app will ask every time.
2. Record the visit. On phones, recording will continue when you lock the
   screen or switch apps. If a call interrupts capture, the app will tell you
   and wait for your confirmation before restarting. Stop at any time.
3. Transcribe the recording on the same device. Tap a timestamp to check
   what you heard. This is the first planned usable release.
4. In a later release, review a plain-language summary with medications,
   follow-up tasks, and questions raised during the visit. Each item will link
   to its source so you can check it.

Transcription can miss a word or get a number wrong. A summary can repeat that
mistake. You'll still have the recording if transcription fails and the
transcript if summarization fails. The app won't diagnose or recommend treatment.

## Planned after the first release

- Prepare questions before a visit, take notes during or afterward, and
  bookmark moments in the recording. Your notes will stay separate from
  what people said.
- Import existing audio after confirming everyone agreed to the recording.
- Read English and Spanish translations of transcripts and summaries
  alongside the originals. Both directions will work on your device.
- Ask questions about a visit, then eventually across your visit history.
  Answers will cite the visit and passage or say when the record is unclear.
- Keep separate profiles for family members in your care. Search and
  questions will stay within the selected profile.

## What stays on your device

The app will process audio, transcripts, and summaries locally, without an
account, analytics, or cloud inference. You can choose to download models or
import compatible files offline. Once models are installed, you can use the
whole visit workflow without an internet connection.

The app will encrypt your local visit folders and optional SQLite search
index by default. You can rebuild the index from the folders.
Recordings stay until you delete them or set a retention period.
After audio expires, you can still read the transcript but can't replay it.

Planned exports include text, PDF, transcripts, and original audio. You'll
also be able to move or back up visits using encrypted archives. Only you
initiate exports and sharing. Ordinary exports may be unencrypted, and a
sync or backup service could copy them. Deleting a visit won't erase copies
outside the app.

## How we plan to build it

Tauri v2 will host a React and TypeScript interface. Rust will manage recording,
storage, and local processing. We plan to use [whisper.cpp](https://github.com/ggml-org/whisper.cpp)
for transcription and evaluate [llama.cpp](https://github.com/ggml-org/llama.cpp)
for summaries. [AutoSubs](https://github.com/tmoroney/auto-subs) inspired the desktop design.

We'll test open-source default models on computers with 8 GB of RAM and
evaluate larger options for 16 GB machines. These are targets. We'll measure
phone performance separately before announcing support for specific devices.

## Contributing and licensing

Read the [contributor guide](AGENTS.md) and [development roadmap](roadmap.md).
Use synthetic visits only. Never submit real patient information.

The application uses the [Apache-2.0 license](LICENSE). Models have their own
licenses. The app will remain free. Optional donations and GitHub Sponsors are
the planned sources of funding.
