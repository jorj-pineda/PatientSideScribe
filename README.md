# Patient Side Scribe

Patient Side Scribe is a free, open-source app for patients who want to remember
what happened at a medical appointment. The goal is to let you look up a follow-up
task and replay the moment it came up.

**Status: early development, before version 0.1.** The desktop app can record a visit in
English or Spanish after you confirm that everyone agreed. It saves the audio in
an encrypted folder. You can list, play, and delete those recordings in the app.
After you add the [model](#add-the-transcription-model), it can also
[transcribe](#transcribe-a-recording) a recording on your computer, save the encrypted
transcript, and play the recording from a line. It also shows one fictional visit. Recording, playback, and
transcription have been tested only with synthetic audio, so do not rely on the app for
a real appointment.
Version 0.1 will support macOS and Windows. Android and iPhone will come later
and work without a computer. Release dates and device requirements are open.
Version 0.1 will support one patient profile, with the interface,
consent prompts, and transcription available in English and Spanish.
See the [roadmap](roadmap.md) for what 0.1 includes.

## Run the development build

Install Node.js 22.12 or newer, stable Rust, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.
From the PatientSideScribe repository root, run `npm ci` and then `npm run dev`.
The app starts in Spanish if your device language is Spanish, otherwise in
English. Use the language control to switch. The app remembers your choice
on this device when local storage is available.

The Rust build also compiles whisper.cpp, so install [CMake](https://cmake.org/download/).
On Windows, install [LLVM](https://github.com/llvm/llvm-project/releases) too.
If the build cannot find `libclang`, set `LIBCLANG_PATH` to LLVM's `bin` folder.
The app uses whisper.cpp to transcribe.

To check playback, consent, model setup, and transcription in a browser, install the headless Chromium browser with
`npx playwright install chromium --only-shell` after `npm ci`.
Run `npm run test:playback`. The test starts its own local server.

### Processor support

[.cargo/config.toml](.cargo/config.toml) sets the processor features whisper.cpp may use,
so a build does not depend on the computer that made it. `whisper-rs` runs with
no optional features, which leaves out Metal and other GPU support.

| Computer | Oldest processor | Flags |
|---|---|---|
| Mac | Apple M1, macOS 11 | `GGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16` |
| Windows x64 | Any with SSE4.2 | `GGML_SSE42=ON`. AVX, AVX2, BMI2, FMA, and F16C are off. |

Both use `GGML_NATIVE=OFF`. We do not test Intel Macs or Windows on Arm.
We have timed transcription only with short synthetic clips on [one Mac](models/README.md#test-transcription).
The Windows build may be slow because whisper.cpp keeps much of its faster x64 code
for AVX and newer.

Run Cargo inside this repository so it reads the file. After changing a flag, run
`cargo clean --manifest-path src-tauri/Cargo.toml -p whisper-rs-sys`.
Cargo does not rebuild whisper.cpp for a flag change alone.
To see the features in your build, run
`cargo test --manifest-path src-tauri/Cargo.toml --test whisper_native -- --nocapture`.

## Record a visit

1. Select **Record a visit…** and type a passphrase of at least 12 characters
   twice. Keep it to open the recording. The app does not store
   it and has no recovery method yet.
2. Ask everyone out loud, including your clinician. Check the box and select
   **Start recording**. To refuse, select **Do not record** or press Escape.
3. The first time, macOS asks whether the app may use the microphone.
4. While recording, the app shows the elapsed time, the microphone level, and a
   **Stop recording** button. It warns you if it hears nothing for a few seconds.
5. On a Mac, a red record icon also appears in the menu bar while a recording starts,
   runs, or saves. Click it to stop or cancel from another app. The labels are in
   English and Spanish, and the menu shows nothing about the visit. If the app
   cannot show the icon, it tells you to stop from its window.
6. Select **Stop recording**. The app shows the folder with your recording.

Rust opens the microphone only after it uses up your confirmation, and each
confirmation works once. The prompt wording has not had external review.

The recording ends if you close or reload the window, quit, lose the microphone,
run out of disk space, or put the computer to sleep. A clock that jumps forward by
more than two seconds also ends it. The app keeps the audio saved so far and shows
the reason if it is still open. It never restarts by itself. You have to ask
everyone again. A crash can lose the current five-second segment and any
audio still waiting to be written.

### Play or delete a recording

1. Find it under **Your recordings**, newest first. The app does not list
   recordings while it records.
2. Select **Unlock…** and type the passphrase you chose for that recording.
   The date and length shown before that are estimates from file dates and names.
3. Select **Play**. Playback never starts by itself. Move with the slider or
   the 10-second buttons.
4. Select **Lock recording** when you are done. The app also locks it when you
   unlock another one, start recording, reload or close the window, or delete it.
   It also locks after 5 minutes without playback or use of the playback controls.
   Time the computer spends asleep counts.

To delete it, unlock it, select **Delete recording…**, and confirm. The app deletes
the recording files, the transcript, unfinished files, and Finder’s hidden metadata file
if present. It refuses to delete a folder containing unexpected items.
Recordings require a local filesystem that supports file locking.
On Apple devices, the filesystem must also support exclusive renames
(`RENAME_EXCL`) so the app can save files without overwriting existing ones.
Recording cannot start without this support. We tested APFS and HFS+ on macOS.

The app says when a recording was interrupted, has no end record, or is missing
audio files. It checks the rest of the audio as it plays. If a part is missing or
damaged, playback stops there and offers to skip it. Playback stops when
the audio driver reports an output change. Pause before unplugging headphones.

The app keeps decrypted audio in memory and never writes it to a file. The key and
the audio stay in the Rust side of the app, and the interface receives neither.

### Where recordings are stored

Each recording is a folder with a random name under
`Patient Side Scribe/visits` in your home folder.

| File | Contents |
|---|---|
| `key.age` | The key for this recording, locked with your passphrase |
| `visit.age` | Profile ID, visit ID, consent time, and prompt version |
| `audio-000001.wav.age`, … | Up to five seconds of audio each, in order |
| `end.age` | How the recording ended and its length. Missing after a crash |
| `transcript.age` | The latest transcript, if you made one |

You can also open the files without the app, with
[age](https://github.com/FiloSottile/age) 1.3 or newer. On macOS with Homebrew,
run `brew install age`. Then open Terminal in the recording's folder and run these
commands. They ask for your passphrase once. This writes **unencrypted audio**
to a new folder in your home directory. Backup software may copy those files.

```bash
(
set -e
umask 077
KEY="$(age -d key.age)"
age -d -i <(printf '%s\n' "$KEY") visit.age
output="$(mktemp -d "$HOME/visit-audio.XXXXXX")"
printf 'Audio folder: %s\n' "$output"
for part in audio-*.wav.age; do
  age -d -i <(printf '%s\n' "$KEY") -o "$output/${part%.age}" "$part"
done
)
```

These commands use the file names as they are. They do not check segment order.
The new WAV files are not encrypted. Anyone who can use your computer can play
them, and a sync or backup service may copy them. Delete them when you are done.

To read the transcript in Terminal, run this in the same folder. The text may
remain visible in your terminal history.

```bash
(
set -e
KEY="$(age -d key.age)"
age -d -i <(printf '%s\n' "$KEY") transcript.age
)
```

If a recording does not unlock, for example because you forgot the passphrase,
the app cannot delete it.
Move its folder to the Trash instead. Delete only that folder
from the Trash when you are ready. Copies
made by backup software stay. Losing `key.age` makes the whole recording
unreadable, so keep the folder together if you move it.

### Limits

- Other people can see when you recorded and about how long from file dates,
  names, and sizes. The contents are encrypted.
- For new recordings (version 2), the app checks the number inside each encrypted
  WAV before playing it. If someone swaps files or copies one over another,
  the app treats the misplaced audio as damaged. Older recordings (version 1)
  still play, but lack this check.
- Without an end record after a crash, the app cannot tell whether files are
  missing from the end.
- The app records the system's default microphone as mono WAV at that
  microphone's own rate. One hour at 48 kHz takes about 350 MB.
- CI runs recording tests on macOS and Windows using synthetic audio and
  simulated failures. Recording and playback on physical Windows, Linux, and
  mobile devices remain untested. Separate tests recovered saved audio after
  temporary APFS and HFS+ volumes filled up on macOS and an NTFS volume filled
  up on a Windows CI runner. We haven't tested power loss,
  sleep, screen lock, or a disconnected microphone on real hardware.
- On Windows, the app syncs each encrypted recording file and asks Windows
  to write its final name to disk before returning. The newest files may
  still be missing after a power loss.
- The menu bar icon has been tested on one Mac with synthetic audio. macOS can hide
  icons when the menu bar is full, and the app cannot tell. The same control
  is built for the Windows system tray but has not run on Windows. Windows
  may keep it in the overflow area and does not tell the app if adding it fails.
  Linux has no such icon. You can always stop from the app window.

## Add the transcription model

The app needs Whisper Large-v3 Turbo to transcribe. It accepts no other model.

1. Download [ggml-large-v3-turbo.bin](https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo.bin) (1.6 GB)
   in your browser. The app never downloads it. After this step you can work offline.
2. Under **Transcription model**, select **Import model…** and choose the file.
   The app copies it and compares its size and SHA-256 with
   [the pinned catalog](models/whisper.json). It refuses any other file.
3. You can delete the file you downloaded. The app uses its own copy.

**Check model** reads the whole saved file again. The app does not assume that a file
is right because it is there. **Replace model…** keeps the saved file until the
new one passes the same check. If you cancel or the import fails, the saved file and the file
you chose stay as they were. Starting a recording stops an import or a check.

The app keeps its copy in this folder, separate from your visits:

| Computer | Folder |
|---|---|
| Mac | `~/Library/Application Support/io.github.jorj-pineda.patientsidescribe/models` |
| Windows | `%LOCALAPPDATA%\io.github.jorj-pineda.patientsidescribe\models` |

To remove the model, quit the app and delete that folder. This does not affect recordings.
Backup software may copy the model. If the app crashes during an import,
a file named `import-….part` can stay there until the next import.

## Transcribe a recording

1. Unlock the recording under **Your recordings**.
2. Choose the language that people spoke. It does not have to match the interface.
   **Detect English or Spanish** decides again about every 30 seconds and takes longer.
   If you choose the wrong language, the text can come out translated.
3. Select **Transcribe**. You can play the recording while you wait, or cancel.
4. Check anything important against the recording. The model can miss words, get
   them wrong, or include words nobody said. The app never corrects its text.

Each line shows when it was said, using the same times as playback. If audio is missing or
damaged, the transcript shows that range as a gap. The model never hears the gap,
and no line continues across it.

Select a line to play the recording from there. You can use the mouse, or the Tab and
Enter keys. Gaps cannot be selected. If the audio for a line has since been lost, playback
stops there and says so.

### Saved transcripts

When transcription finishes, the app encrypts the transcript with the recording's own key and
saves it as `transcript.age` in the recording's folder. It never writes the text to a file
unencrypted. The file holds a format version, the visit ID, the model and its SHA-256, the
language you chose, and the lines and gaps with their times. The format can still change
before version 0.1.

The transcript opens when you unlock the recording and disappears when it locks. You do not
need the model to read it. **Transcribe again** replaces it only when the new transcript is
ready. Canceling before replacement or a failed transcription leaves the earlier
file intact. If the app cannot confirm a save, it reopens the file on disk so
you can check which transcript is there.

If the app cannot read the transcript, it tells you. You can still play and delete the
recording. Deleting the recording deletes its transcript too.

If the recording locks before the transcript is ready, transcription stops. The
recording still locks after 5 minutes unless you play it or use the controls, so play
it during a long transcription.

Starting a recording also stops transcription. The app drops the recording's key at once.
The model can take a few more seconds to finish its current step and free its memory.
Until then, the app says that the model is in use.

Loading the model checks all 1.6 GB again and briefly holds two copies in memory.
Expect the app to use almost 4 GB at that moment. We have not tested a computer
with 8 GB.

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
fictional visit only. Copies must match the bundled sample. Recordings use a different format.

## How a visit will work

1. Ask everyone present for permission to record. Confirm consent in the app
   before starting the microphone. The app will ask every time.
2. Record the visit. Recording will continue when you lock the screen or
   switch apps. If something interrupts capture, the app will tell you
   and wait for your confirmation before restarting. Stop at any time.
3. Transcribe the recording on the same device. Tap a timestamp to check
   what you heard. This is version 0.1.
4. In a later release, review a plain-language summary with medications,
   follow-up tasks, and questions raised during the visit. Each item will link
   to its source so you can check it.

Transcription can miss a word or get a number wrong. A summary can repeat that
mistake. You'll still have the recording if transcription fails and the
transcript if summarization fails. The app won't diagnose or recommend treatment.

## Planned after version 0.1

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
account, analytics, or cloud inference. The app's own code will
make no network connections in version 0.1. If the system component that displays
the interface makes any, we will list them here. You will download the
transcription model yourself and import the file. A later version may offer downloads in the app.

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
storage, and local processing. We use [whisper.cpp](https://github.com/ggml-org/whisper.cpp)
for transcription and plan to evaluate [llama.cpp](https://github.com/ggml-org/llama.cpp)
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
