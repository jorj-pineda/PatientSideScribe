# Patient Side Scribe

Patient Side Scribe is a free, open-source app for patients who want to remember
what happened at a medical appointment. The goal is to let you look up a follow-up
task and replay the moment it came up.

**Status: early development, before version 0.1.** The desktop app can record a visit in
English or Spanish after you confirm that everyone agreed. It saves the audio in
an encrypted folder. One passphrase opens all your recordings, and a
[recovery code](#set-up-your-library) lets you replace it if you forget it.
You can list, play, and delete recordings in the app.
After you add the [model](#add-the-transcription-model), it can also
[transcribe](#transcribe-a-recording) a recording on your computer, save the encrypted
transcript, and play the recording from a line. Recording, playback, and
transcription have been tested only with synthetic audio, so do not rely on the app for
a real appointment.
Version 0.1 will support macOS and Windows. Android and iPhone will come later
and work without a computer. Release dates and device requirements are open.
Version 0.1 will support one patient profile, with the interface,
consent prompts, and transcription available in English and Spanish.
See the [roadmap](roadmap.md) for what 0.1 includes.
To test an installed build with a fictional visit, use the
[recording checklist for macOS and Windows](recording-checks.md).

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
The app uses whisper.cpp to transcribe. The optional check for overlapping voices uses
[tract](https://github.com/sonos/tract) (MIT or Apache-2.0). Cargo builds tract into the
app, so there is nothing else to install.

To check library setup, playback, consent, model setup, and transcription in a browser, install the headless Chromium browser with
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

These flags apply to whisper.cpp only. tract looks for newer processor features when it runs
and does not need them.

Run Cargo inside this repository so it reads the file. After changing a flag, run
`cargo clean --manifest-path src-tauri/Cargo.toml -p whisper-rs-sys`.
Cargo does not rebuild whisper.cpp for a flag change alone.
To see the features in your build, run
`cargo test --manifest-path src-tauri/Cargo.toml --test whisper_native -- --nocapture`.

### Check dependencies

CI checks what goes into the macOS and Windows builds on every pull request and on pushes to `main`.
The checks need no compiled app. To run them yourself, install
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny/releases) 0.22.3 and run these
commands from the repository root:

```bash
cargo-deny --manifest-path src-tauri/Cargo.toml --locked --target aarch64-apple-darwin check advisories bans sources
cargo-deny --manifest-path src-tauri/Cargo.toml --locked --target x86_64-pc-windows-msvc check advisories bans sources
node --test .github/scripts/npm-packages.test.mjs
npm run build:web
node --test .github/scripts/bundle.test.mjs
npm audit --package-lock-only --include=dev
```

| Check | Fails when |
|---|---|
| Rust crates, once for each system | A crate has a security advisory, comes from outside crates.io, or is on the network list in [deny.toml](src-tauri/deny.toml) |
| npm packages in the app | `package-lock.json` gains a production package that is not on the [reviewed list](.github/scripts/npm-packages.test.mjs), or Vite bundles a package from `node_modules` missing from that production list in the app or a web worker |
| `npm audit` | Any npm package has a known vulnerability, including development tools |

`Cargo.lock` lists `reqwest` and `hyper`, but neither build uses them. The Rust check
follows the dependencies of each build, so an entry in `Cargo.lock` alone does not fail it.

If a check fails, remove or update the dependency. Do not add an exemption to make CI pass.

These checks do not prove that the app stays offline. They cannot see:

- Rust code that opens a connection with the standard library, such as `std::net::TcpStream`.
- Code that calls the operating system's network functions directly, including C and C++ code
  such as whisper.cpp.
- Interface code that uses browser features such as `fetch` or `WebSocket`.
- A network crate that is not on the list.
- Copied source files or linked development packages outside `node_modules`.
- Connections that the system webview or the Windows installer makes.

A separate CI check watches the installed app and its child processes for connections while
it unlocks and deletes a synthetic recording. On Windows, another check repeats those steps
with the web blocked. The [roadmap](roadmap.md) requires a longer test,
from first launch through recording, transcription, and deletion. That test has not been done yet.

## Install a test build

CI builds release installers for Apple silicon Macs and 64-bit Windows on
pushes to `main`. To request installers, select **Run workflow** on the CI page
or start a pull request title with `[installers]` before opening it or pushing
another commit.

Use these installers only for made-up visits. Both systems may warn you because
the installers lack a trusted developer signature. Only bypass a warning after
you verify the source of the build.

1. Sign in to GitHub and open a successful push to `main` on the
   [CI page](https://github.com/jorj-pineda/PatientSideScribe/actions/workflows/ci.yml).
   For a test branch, use only a successful run you requested and verify the repository,
   branch and commit before downloading.
2. Under **Artifacts**, download the `.dmg` file for a Mac or the `.exe` file for
   Windows. GitHub deletes these files after 90 days.

On a Mac, open the `.dmg` file and drag the app to **Applications**. Open the app
and close the warning. Then open **System Settings > Privacy & Security**, select
**Open Anyway**, and confirm. macOS may ask for microphone permission again
after you install a newer test build.

On Windows, open the `.exe` file. If SmartScreen appears, select **More info** and
then **Run anyway**. The app installs for the current user only. If the computer
does not have Microsoft's WebView2 component, setup installs the copy inside the
`.exe` file. Setup does not need the internet.

## Set up your library

Do this once, before your first recording.

1. Under **Your recordings**, type a passphrase of at least 12 characters twice
   and select **Continue**.
2. Write the recovery code on paper and keep it somewhere safe. The app shows it only
   during setup and does not store it.
3. Select **I wrote it down**, type the code back, and select **Finish setup**.

The passphrase opens your recordings. The recovery code replaces a forgotten passphrase.
**If you lose both, nobody can open your recordings again.** There is no other way in.

Nothing is saved until you type the code back. If you quit before that, start again and
write down the new code.

If you have recordings from before the library, each one keeps its own passphrase. The
recovery code does not open them.

### If you forget your passphrase

1. Select **I forgot my passphrase…** under **Your recordings**.
2. Type the recovery code and a new passphrase twice, then select **Save new passphrase**.
3. Unlock the library with the new passphrase.

This replaces one small file. It does not change your recordings, and the recovery code keeps
working. A backup from before the change still opens with the old passphrase.

### Back up your library

Copy the whole `Patient Side Scribe` folder in your home folder. A backup needs the
files whose names start with `library-` as well as the `visits` folder. Without
them, no recording made after setup can be opened, even with the passphrase or the
recovery code. The files are locked, but anyone who has them can try to guess your passphrase.
Keep the recovery code on paper, not in the backup.

To restore, quit the app and copy the whole folder back. Do not mix files from two libraries.

| The app says | What to do |
|---|---|
| A library key file is missing | Use your recovery code, or copy the `library-` files from a backup. |
| The recovery file is missing | You can still open recordings, but not make new ones. Copy the `-recovery.age` file from a backup. The app cannot make a new recovery code yet. |
| Library key files are missing | Copy the `library-` files from a backup. |
| Some recordings need library key files | Copy the `library-` files from the same backup as the recordings. The app never creates a new library over them. You can delete recordings you do not need. |
| The files are damaged or do not belong together | Quit the app and move every `library-` file to another folder. Then copy the set from one backup. If only the `.txt` file is wrong, move just that file away and use your recovery code. |

## Record a visit

1. Select **Record a visit…**. You do not need your passphrase. If a library
   file is missing or does not belong with the others, the app does not record, because
   you might never be able to open the recording.
   Check the microphone name before you start. To change it, choose another
   sound input in system settings. The app reads the name without opening a stream.
2. Ask everyone out loud, including your clinician. Check the box and select
   **Start recording**. To refuse, select **Do not record** or press Escape.
3. The first time, macOS asks whether the app may use the microphone.
4. While recording, the app shows the elapsed time, the microphone level, and a
   **Stop recording** button. It warns you if it hears nothing for a few seconds.
5. On a Mac, a red record icon also appears in the menu bar while a recording starts,
   runs, or saves. Click it to stop or cancel from another app. The labels are in
   English and Spanish, and the menu shows nothing about the visit. If the app
   cannot show the icon, it tells you to stop from its window.
6. Keep the lid open. The app asks the computer to stay awake while it records.
   The screen can still turn off and lock. Closing the lid or choosing Sleep
   ends the recording. If the system refuses the request, the app warns you and
   keeps recording.
7. Select **Stop recording**. The app shows the folder with your recording.

Rust opens the microphone only after it uses up your confirmation, and each
confirmation works once. The prompt wording has not had external review.

The recording ends if you close or reload the window, quit, lose the microphone,
run out of disk space, or put the computer to sleep. A clock that jumps forward by
more than two seconds also ends it. The app keeps the audio saved so far and shows
the reason if it is still open. It never restarts by itself. You have to ask
everyone again. A crash can lose the current five-second segment and any
audio still waiting to be written.

### Play or delete a recording

1. Under **Your recordings**, type your passphrase and select **Unlock library**. This
   opens every recording made since you set up the library.
2. Find the recording, newest first, and select **Open**. The date and length shown
   before that are estimates from file dates and names. The app does not list
   recordings while it records.
3. Select **Play**. Playback never starts by itself. Move with the slider or
   the 10-second buttons.
4. Select **Close recording** to go back to the list, or **Lock library** when you are done.

The library also locks when you start recording, reload or close the window, or quit. It
locks itself after 5 minutes unless you play a recording, use the playback controls, or scroll,
select, or use the keyboard in a transcript.
Time the computer spends asleep counts. Locking removes the open recording and its
transcript from the window and drops the key from memory.

An older recording has its own passphrase. Select **Unlock…** next to it and type the
one you chose for it. It locks again when you close it.

To delete an open recording, select **Delete recording…** and confirm. If a recording
will not open, select **Delete without opening…** and confirm. The app cannot check what is
inside, so look at the date first. You do not need a passphrase, just as you would not
need one to delete the folder yourself.

The app deletes the recording files, the transcript, unfinished files, and Finder’s
hidden metadata file if present. It refuses to delete a folder containing unexpected
items, or a recording that is being recorded, played, or transcribed, also in another
window of the app.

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

Everything is in the `Patient Side Scribe` folder in your home folder.

Early builds could also save an encrypted copy of a fictional visit in
`visits/c2a9f4d7-1e38-4b6a-8f05-7d2b9e64c310`. The app no longer uses it. If you have that
folder, you can delete it.

| File | Contents |
|---|---|
| `library-….txt` | The library’s public key, which locks new recordings. It cannot open them. |
| `library-…-passphrase.age` | The library’s private key, locked with your passphrase |
| `library-…-recovery.age` | The same private key, locked with your recovery code |
| `library.lock` | An empty file that keeps two windows of the app from changing the library at once. A backup does not need it. |
| `visits` | One folder with a random name for each recording |

The three `library-` files of one library share the same 16 characters in their names.
Each recording's folder holds these files:

| File | Contents |
|---|---|
| `key.age` | The key for this recording, locked with the library's public key. In older recordings, it is locked with the recording's own passphrase. |
| `visit.age` | Profile ID, visit ID, consent time, and prompt version |
| `audio-000001.wav.age`, … | Up to five seconds of audio each, in order |
| `end.age` | How the recording ended and its length. Missing after a crash |
| `transcript.age` | The latest transcript, if you made one |

You can also open the files without the app, with
[age](https://github.com/FiloSottile/age) 1.3 or newer. On macOS with Homebrew,
run `brew install age`. Then open Terminal in the recording's folder and run these
commands. They ask for your library passphrase once. This writes **unencrypted audio**
to a new folder in your home directory. Backup software may copy those files.

```bash
(
set -e
umask 077
LIBRARY="$(age -d ../../library-*-passphrase.age)"
KEY="$(age -d -i <(printf '%s\n' "$LIBRARY") key.age)"
age -d -i <(printf '%s\n' "$KEY") visit.age
output="$(mktemp -d "$HOME/visit-audio.XXXXXX")"
printf 'Audio folder: %s\n' "$output"
for part in audio-*.wav.age; do
  age -d -i <(printf '%s\n' "$KEY") -o "$output/${part%.age}" "$part"
done
)
```

- **With the recovery code:** replace `-passphrase.age` with `-recovery.age`. Type the code
  in capital letters with its hyphens.
- **For an older recording:** replace the two lines that start with `LIBRARY=` and `KEY=` with
  `KEY="$(age -d key.age)"`. Type that recording's own passphrase.

These commands use the file names as they are. They do not check segment order.
The new WAV files are not encrypted. Anyone who can use your computer can play
them, and a sync or backup service may copy them. Delete them when you are done.

To read the transcript in Terminal, run this in the same folder, with the same changes
for a recovery code or an older recording. The text stays visible in the Terminal window
until you clear it.

```bash
(
set -e
LIBRARY="$(age -d ../../library-*-passphrase.age)"
KEY="$(age -d -i <(printf '%s\n' "$LIBRARY") key.age)"
age -d -i <(printf '%s\n' "$KEY") transcript.age
)
```

We ran these commands with age 1.4.0 on macOS, using synthetic recordings.

Losing `key.age` makes the whole recording unreadable, so keep the folder together if
you move it. Copies made by backup software stay after you delete a recording.

### Limits

- Other people can see when you recorded and about how long from file dates,
  names, and sizes. The contents are encrypted.
- For recordings since version 2 of the format, the app checks the number inside each encrypted
  WAV before playing it. If someone swaps files or copies one over another,
  the app treats the misplaced audio as damaged. Older recordings (version 1)
  still play, but lack this check.
- Someone who can change files on your computer could replace the library's public key.
  New recordings would then be locked for that person and not for you. The app
  refuses to record if the key does not match the file names, but it cannot
  detect a complete swap until you next unlock the library. The
  [threat model](docs/threat-model.md) covers this.
- The app notices a library file that is missing or cut short before it records. It cannot
  tell whether a locked file has damage inside until you open it. Unlock the library
  from time to time, and keep a backup.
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
- On macOS and hosted Windows, a test confirms that the system lists the app's
  request to stay awake during a synthetic recording and drops it afterward.
  We haven't tested an hour with the screen locked. Windows laptops may still
  sleep on battery power.
- The menu bar icon has been tested on one Mac with synthetic audio. macOS can hide
  icons when the menu bar is full, and the app cannot tell. The same control
  is built for the Windows system tray but has not run on Windows. Windows
  may keep it in the overflow area and does not tell the app if adding it fails.
  Linux has no such icon. You can always stop from the app window.

## Add the transcription model

The app needs Whisper Large-v3 Turbo to transcribe. It accepts no other transcription model.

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

OpenAI made the model and released it under the
[MIT license](https://github.com/openai/whisper/blob/main/LICENSE). The file is a copy
converted to the format the app reads, from the
[whisper.cpp model repository](https://huggingface.co/ggerganov/whisper.cpp).

### Add the overlapping voices model (optional)

With this 6 MB model, the app can mark moments where voices may overlap. You can transcribe
without it.

1. Download [model.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0/resolve/9403a6902bb58e3d5ae8c7e77c3422de279db2e0/model.onnx)
   in your browser.
2. Under **Overlapping voices model (optional)**, select **Import model…** and choose the file.

The app compares it with [its pinned catalog](models/overlap.json), checks it again before each
use, and keeps its copy in the same folder as the transcription model. The model is pyannote
segmentation 3.0, Copyright (c) 2022 CNRS, under the
[MIT license](https://huggingface.co/pyannote/segmentation-3.0/blob/main/LICENSE).

## Transcribe a recording

1. Unlock the library under **Your recordings** and open the recording.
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

### Check for overlapping voices

Whisper can lose or mix up words when people talk at the same time. If you added the optional
model, select **Check for overlapping voices** before you transcribe. It is off each time you
open a recording. The check runs on your computer and never changes the text.

A warning appears beside each line where voices may overlap. **Review from…** plays that moment
from one second earlier, or from the end of missing audio if that is closer. If the model wrote
no line for that moment, the warning stands between the lines. If there is no audio
left there, it has no button.

**A line without a warning can still be wrong.** The check can miss voices and can mark background
noise. It does not mark overlaps shorter than about 0.2 seconds, say who spoke, or
recover lost words. We have run it only on short synthetic clips and have not measured its accuracy on
real visits.

The transcript says whether the check was skipped, could not run, or marked nothing. If the check fails,
the app still saves the transcript.

### Saved transcripts

When transcription finishes, the app encrypts the transcript with the recording's own key and
saves it as `transcript.age` in the recording's folder. It never writes the text to a file
unencrypted. The file holds a format version, the visit ID, the model and its SHA-256, the
language you chose, and the lines and gaps with their times. It also records whether the app checked
for overlapping voices, with which model, and the times it marked. Transcripts from before this check
still open and count as not checked. The format can still change before version 0.1.

The transcript opens with the recording and disappears when you close it or the library locks. You do not
need the model to read it. **Transcribe again** replaces it only when the new transcript is
ready. Canceling before replacement or a failed transcription leaves the earlier
file intact. If the app cannot confirm a save, it reopens the file on disk so
you can check which transcript is there.

If the app cannot read the transcript, it tells you. You can still play and delete the
recording. Deleting the recording deletes its transcript too.

Transcription continues if the library locks itself after 5 minutes or if you close the
recording. The app then keeps only that recording's key, saves the finished transcript
encrypted, and shows none of its text until you unlock the library. The list under **Your recordings**
shows the progress and lets you cancel.

The app asks the computer not to fall asleep while it transcribes. Closing the lid or choosing
Sleep still pauses the work. We verified the request during transcription on one Mac.
We have yet to test transcription on a physical Windows computer.

Transcription stops if you lock the library, start a recording, or quit. For an older recording
with its own passphrase, it also stops if you close that recording or open another. The app drops
the recording's key at once. The list says why it stopped until you try again or quit the app.
To retry, open the recording and select **Transcribe** or **Transcribe again**.

The model can take a few more seconds to finish its current step and free its memory. If you
retry or delete the recording during that time, the app waits for the model first.

Loading the model checks all 1.6 GB again and briefly holds two copies in memory.
Expect the app to use almost 4 GB at that moment. We have not tested a computer
with 8 GB.

The model misses our accuracy targets, above all for medication names and for negations in Spanish.
It can also invent text during long pauses. See the [scores and what is untested](models/screen/turbo-status.md).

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
