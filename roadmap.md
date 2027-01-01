# Patient Side Scribe development roadmap

**Current target: version 0.1 for macOS and Windows.** Recording, playback, and
deletion work with synthetic audio. The app can transcribe a saved visit, save the
encrypted transcript, and play the recording from a line. One library passphrase opens
every new recording. Next, record with real microphones, finish the model comparison
in step 2, and confirm step 3 in CI.

## Version 0.1

A patient can record a visit with consent, transcribe it offline in English or
Spanish, and select a line to hear that moment. Version 0.1 runs on macOS and
Windows with one patient profile. The whole workflow works offline, and the
app's own code makes no network connections.

### 0.1 is ready when

On a physical Mac and a physical Windows laptop, using an installed release build
and a synthetic visit, a tester can do all of the following without a network
connection or development tools:

1. Set up the library passphrase and write down a recovery code.
2. Confirm consent and record for an hour with the screen locked. Use battery
   power unless step 1 documents a limit for that computer.
3. Import the model, then transcribe one visit spoken in English and one spoken
   in Spanish. Each transcript stays in the language that was spoken.
4. Quit, reopen, unlock, and play the audio from a transcript line.
5. Reset a forgotten passphrase with the recovery code.
6. Delete the visit and find none of its files left in the library.

Every item in steps 1 to 5 below must also be complete.

### Not in 0.1

- Android, iPhone, and Linux.
- Summaries, translation, and questions about visits.
- Notes, bookmarks, audio import, search, and multiple profiles.
- Exports and encrypted archives. Patients can select and copy transcript text.
- In-app model downloads, a choice of models, and unverified models.
- Live transcription and speaker labels.
- Configurable retention. The app keeps audio until the patient deletes it.

Until step 2 works, do not add storage fault tests or player features. Fix bugs
that lose audio or bypass consent at any time. New files and keys still need
tests for the behavior they add.

## Path to 0.1

Steps 1 and 2 can run at the same time. Steps 3 to 5 follow step 2 in order.
Open hardware checks in step 1 do not block steps 3 and 4, but step 1 must be
complete before step 5. Start the signing decision now, because enrollment and
identity checks depend on outside organizations.

### Step 1. Record a real visit without losing it

- [x] Build macOS and Windows installers in CI. They can be unsigned at first.
      Run the hardware checks below with an installed build. CI installs and
      opens each one on a hosted runner. The macOS build is for Apple silicon.
- [ ] Record with a real microphone on macOS and Windows. Check the permission
      prompt, a refusal, app switching, a disconnected device, and Stop from
      the menu bar and the Windows system tray.
- [ ] Keep the computer awake while recording and release the request when
      recording ends for any reason. Warn the patient that closing the lid or
      choosing Sleep ends the recording.
- [ ] Record a synthetic visit for an hour with the screen locked and the laptop
      across the room, once plugged in and once on battery. Check that speech
      stays audible. Start with a Windows laptop that uses Modern Standby, which
      may end the request to stay awake on battery. If it does, tell the patient
      to plug in before recording and document the limit.
- [ ] Show the name of the microphone that the app will use. Reading the name
      must not open a stream.
- [ ] Check forced sleep, wake, and the automatic lock on real hardware.
- [ ] List, play, lock, and delete a visit in the app on Windows.

**Ready when** both computers save an hour of audio, and every early ending is
reported with the audio saved so far.

### Step 2. Transcribe one saved visit

Use the existing passphrase unlock. Treat the transcript format as provisional
until step 3 is complete.

- [x] Jorge approved the [accuracy targets](models/screen/README.md) for English
      and Mexican Spanish before the model runs on December 25, 2026.
- [ ] Compare Whisper Base and Small outside the app on a small synthetic set. If
      Base misses a target, change the default before building around it.
- [x] Build whisper.cpp through whisper-rs on macOS and Windows in CI. Set the
      oldest supported processor and decide whether to support Intel Macs.
      [Both CI jobs passed](https://github.com/jorj-pineda/PatientSideScribe/actions/runs/52794485368)
      for [pull request 55](https://github.com/jorj-pineda/PatientSideScribe/pull/55)
      on December 30, 2026. The README lists the [processors](README.md#processor-support).
- [x] Import a local model file. Accept it only if its size and SHA-256 match
      [the pinned catalog](models/whisper.json). Check the file again before each
      use. Test missing, truncated, changed, and wrong files. Replacing the model
      must not affect recordings or transcripts.
      [Both CI jobs passed](https://github.com/jorj-pineda/PatientSideScribe/actions/runs/52823264692)
      for [pull request 56](https://github.com/jorj-pineda/PatientSideScribe/pull/56)
      on December 30, 2026.
- [x] Decrypt and resample the audio to 16 kHz in parts, so memory does not
      grow with the length of the visit. Keep decrypted audio out of files.
      [Both CI jobs passed](https://github.com/jorj-pineda/PatientSideScribe/actions/runs/52827775929)
      for [pull request 58](https://github.com/jorj-pineda/PatientSideScribe/pull/58)
      on December 30, 2026.
- [x] Skip missing and damaged audio and mark the gap in the transcript. Do not
      replace it with silence. Keep later timestamps aligned with playback.
      [Both CI jobs passed](https://github.com/jorj-pineda/PatientSideScribe/actions/runs/52834372618)
      for [pull request 59](https://github.com/jorj-pineda/PatientSideScribe/pull/59)
      on December 30, 2026.
- [x] Let the patient choose the spoken language or automatic detection,
      separately from the interface language. Keep Whisper's translation off.
      [Both CI jobs passed](https://github.com/jorj-pineda/PatientSideScribe/actions/runs/52834372618)
      for [pull request 59](https://github.com/jorj-pineda/PatientSideScribe/pull/59)
      on December 30, 2026.
- [x] Save an encrypted transcript with a format version, the model, the language
      setting, and the visit ID. Extend deletion to the transcript and its partial files.
      [Both CI jobs passed](https://github.com/jorj-pineda/PatientSideScribe/actions/runs/52842509252)
      for [pull request 60](https://github.com/jorj-pineda/PatientSideScribe/pull/60)
      on December 30, 2026.
- [x] Reopen the transcript and select a line to play it.
      [Both CI jobs passed](https://github.com/jorj-pineda/PatientSideScribe/actions/runs/52842509252)
      for [pull request 60](https://github.com/jorj-pineda/PatientSideScribe/pull/60)
      on December 30, 2026.

**Ready when** a saved synthetic visit in either language can be transcribed
offline, reopened, played from a line, and deleted on both platforms.

### Step 3. Unlock the library once

One library key replaces the passphrase for each recording. The patient types
nothing secret at the appointment. Fresh consent is still required every time.

Synthetic tests passed on a MacBook Pro (M1 Pro, macOS 26.7.3) and in
[macOS and Windows CI](https://github.com/jorj-pineda/PatientSideScribe/actions/runs/52851735179)
at `53aabbc`. The installed-app walkthrough is still outstanding.

- [x] Create one library identity at first use. Save its private half twice,
      once locked with the passphrase and once with a random recovery code of
      at least 128 bits. `age` needs a separate file for each. Keep these files in
      `Patient Side Scribe` beside `visits`, so one folder backs up everything.
- [x] Ask the patient to write down the recovery code and enter it once before
      the first recording. Explain that losing both secrets is permanent.
- [x] Give each new visit its own key, locked to the library's public key.
- [x] Reset the passphrase with the recovery code without rewriting visits.
      Test a reset interrupted at each write.
- [x] Before recording, check that the library files are present and belong
      together. Refuse to record if they do not. Test a partial restore. At
      unlock, check that the public key matches the private key. A deliberately
      swapped public key cannot be detected before unlock, so list that risk in
      the [threat model](docs/threat-model.md).
- [x] Allow first-time setup when only version 1 and 2 visits exist. If any visit
      needs a missing library key, or its format is unknown, stop and explain how
      to restore the files. Never create a new library over them.
- [x] Keep version 1 and 2 visits readable with their own passphrases. Do not
      build a migration.
- [x] Let the patient delete a visit that will not unlock, after a separate
      confirmation. Refuse if the visit is being recorded, played, or transcribed,
      including by another copy of the app. Keep the existing checks for links,
      unexpected items, and replaced folders.
- [x] Document that a backup needs the library key files as well as the visits,
      and update the instructions for opening a recording without the app.

**Ready when** a patient can record without typing a passphrase, and can recover
the library on a restored copy after forgetting it.

### Step 4. Make transcripts dependable

Synthetic tests passed on a MacBook Pro (M1 Pro, macOS 26.7.3) and in
[macOS and Windows CI](https://github.com/jorj-pineda/PatientSideScribe/actions/runs/52863539928)
at `81f7cca`. Only the Mac had its wake request verified with the operating system.

Turbo [misses the targets](models/screen/turbo-status.md) in both languages.
The [two-voice screen](models/screen/mixed.md) measured mixed speech and
overlap outside the app. An optional, off-by-default check marks where voices
may overlap. Its accuracy and its use on Windows are untested. Across-room recordings on both computers and the
8 GB benchmark remain open.

- [x] Run one transcription job at a time, with the key for that visit only. Keep
      the computer awake while it runs. The idle lock must not stop it. Locking
      the library, starting a recording, quitting, or canceling must stop it and
      drop the key. Tell the patient how to retry.
- [x] Stop a visit's job and wait for it to end before deleting the visit.
- [x] Count scrolling, selecting, and keyboard use in the transcript as activity
      for the idle lock. When the library locks, remove the transcript text from
      the interface.
- [x] Show progress and allow cancel and retry. A failed or canceled job must
      keep the audio and any earlier transcript.
- [x] Show the transcript warning from [AGENTS.md](AGENTS.md) beside every
      transcript in the selected language.
- [ ] Choose one model for 0.1. Test English, Spanish, and mixed speech with
      noise, overlapping voices, numbers, medication names, and negations.
      Count text invented over silence. Include synthetic visits that the app
      recorded across a room on both test computers. Publish the results and
      known errors.
- [ ] Measure time and peak memory for an hour of audio on an 8 GB computer.
      Aim for no longer than the recording itself.
- [x] Remove the fictional visit and its encrypted copy from the patient's view.

**Ready when** the chosen model meets the written targets in both languages, and
canceling or failing at any stage loses no audio.

### Step 5. Release

- [x] Document the [desktop threat model](docs/threat-model.md), including stolen and synced files,
      visible dates and lengths, lost secrets, malware, model files, and native code.
- [x] Audit Rust and npm dependencies in CI.
- [ ] Watch the installed app and all its child processes, including WebView2,
      with networking on, from first launch through deletion on each platform.
      Repeat offline. Any connection from the app's own code blocks the release.
      Turn off the system webview's own connections where possible. Any that
      remain must carry no visit data, appear in the release notes and the
      README, and have Jorge's approval.
- [x] Fail CI if the macOS or Windows build gains a network client or a Tauri
      network plugin. Check the dependencies built for each platform, because
      `Cargo.lock` also lists clients that these builds do not use.
- [x] Bundle WebView2 in the Windows installer so setup works offline.
- [ ] Search for unencrypted audio and transcript text in app folders, temporary
      files, and logs after recording, transcription, a crash, and deletion.
- [ ] Get outside review of the consent wording and the transcript warning in
      both languages.
- [ ] Check [keyboard use, a screen reader, large text, and dark mode](docs/accessibility-checks.md)
      in both languages.
- [ ] Apply Jorge's signing decision. If approved, sign the Windows installer and
      sign and notarize the macOS app. If not, publish checksums and tested steps
      for opening the unsigned app.
- [ ] Test clean installs and an upgrade that keeps existing visits. Check
      whether microphone permission survives the upgrade. If an unsigned macOS
      build loses it, tell patients to grant it again before an appointment.
- [ ] Publish instructions for installing, setting up the model offline, and
      backing up. List the model's source and license, the tested devices, and
      known limits. Provide a security contact and say where fixes are
      announced, because the app has no updater.

**Ready when** every condition under "0.1 is ready when" passes on the release
candidate, with the evidence linked from the release notes.

## Completed work

### Phase 0. Shared design and privacy rules

- [x] Create the repository and initial project documentation.
- [x] Choose Apache-2.0 for the application.
- [x] Add the Apache-2.0 license text.
- [x] Scaffold the Tauri v2 desktop shell with React, strict TypeScript, and Rust.
- [x] Define a versioned visit folder with an opaque ID, consent metadata,
      and audio.
- [x] Display a synthetic visit in English and Spanish on macOS.
- [x] Save, reopen after a restart, and delete one passphrase-encrypted copy of
      the synthetic visit on macOS. This trial format has fixed profile and
      visit IDs, no consent record, and no passphrase recovery.
- [x] Add ignore rules for private files, synthetic fixtures, and CI checks
      for Rust tests, Clippy, and the frontend build.

### Phase 1. Record and recover a visit

- [x] Ask for verbal consent from everyone present. Require a fresh confirmation
      in the UI and enforce it in Rust before opening the microphone. Rust
      accepts each prompt once and rejects missing, false, canceled, replaced,
      and reused confirmations.
- [x] Store the confirmation time and prompt version with the recording.
      Test refusal, stale confirmations, and denied microphone permission
      with a synthetic source.
- [x] Save WAV audio incrementally with encryption enabled by default.
      Display elapsed time, input activity, recording status, and an
      accessible stop control.
- [x] Send synthetic CPAL errors through the microphone error handler. Check
      that disconnection, an invalid stream, a route change or permission loss
      stops capture before the next buffer. After a route change, verify that
      a new visit needs fresh consent and ignores late errors from the old input.
      A buffer overrun flags a possible gap without stopping the recording.
- [x] Play recordings in the app. List and delete them there. Tested on macOS
      with synthetic recordings.
- [x] Check each segment's position before playback in version 2 recordings.
      Tests swap and duplicate full synthetic segments with and without an end
      record. A version 1 fixture still plays and can be deleted.
- [x] Lock an unlocked recording after 5 minutes without playback or use of the
      playback controls, including time asleep. Tested with synthetic recordings
      and simulated clocks.
- [x] Verify the Rust visit workflow across processes on macOS. A child process
      confirms consent and saves a synthetic version 2 recording. After it exits,
      the parent lists and unlocks the visit, checks every sample through a fake
      speaker, advances the clock five minutes, and verifies that playback and
      deletion require another unlock. It then unlocks and deletes the visit.
- [x] Confirm both the recording and playback processes passed in Windows CI.
- [x] Show recording status and a stop control in the macOS menu bar. Tested with
      a synthetic source while another app was in front.
- [x] Keep a recording's key and saved audio when syncing its folder fails after
      a segment gets its final name. The recording stops with a storage error.
      Tested with synthetic audio on macOS by denying read access to the folder,
      for a first and a later segment.
- [x] Reopen every completed segment after the recording process dies without
      cleaning up. Tested on macOS with synthetic audio by ending a separate
      process between segment writes. The unfinished segment is lost.
- [x] Simulate write failures with synthetic audio in temporary folders on macOS.
      For segments 1 and 2, simulate a full disk halfway through the encrypted
      write. For file sync and rename, simulate a full disk on segment 1 and
      a generic I/O error on segment 2. Reverse those errors for folder sync
      after rename.
      The recorder reports a storage error and stops. Only segments renamed
      before the error count toward playback. Cleanup of unpublished files is
      best effort. Simulate persistent disk-full errors on segments 1 and 3.
      In the first case no visit remains. In the second, the end record also
      fails to save, but the first two segments still unlock and play.
- [x] Exit a separate recording process halfway through writing segment 3 and
      after its file sync but before rename. In both macOS tests the library
      ignores the encrypted partial file and flags the missing end record.
      The tests compare recovered samples and scan the temporary home folders
      for WAV headers and raw synthetic audio.
- [x] Exhaust a temporary 16 MiB HFS+ volume on macOS after saving five
      seconds of synthetic audio. The recorder reports a storage interruption.
      With the volume still full, the library unlocks the visit, reports the
      missing end record and plays exactly the first segment. The test checks
      the recording folder for plaintext audio.
- [x] Repeat on a temporary 64 MiB APFS volume. In the first run, the recorder
      reported 15 seconds saved, including 10 seconds after the filler file
      ran out of space. The saved duration can vary. Verify the storage
      interruption, the first segment and every subsequent published segment
      against the synthetic samples. Check the saved duration and whether
      the library correctly reports the end record. Run both tests on macOS
      with `cargo test --manifest-path src-tauri/Cargo.toml volume_preserves_the_first_segment -- --ignored --test-threads=1`.
- [x] Verify recovery on a full NTFS volume. Hosted Windows CI filled a
      temporary 64 MiB virtual disk, confirmed a storage interruption and
      reopened every published segment with the passphrase. The test compared
      the synthetic samples, checked for plaintext audio and verified that the
      disk image was detached and removed.
- [x] Verify interrupted writes on hosted Windows with synthetic audio in CI.
      The partial write, file sync, rename, persistent disk-full and abrupt
      process exit tests passed on Windows as well as macOS.
      The folder sync failure is simulated. Only Unix runs the permission-based
      tests against an actual folder sync.
- [x] Refuse to overwrite an existing encrypted visit file on Apple platforms.
      On macOS, a collision at the second segment stopped the recorder with a
      storage error and left both files unchanged. iPhone testing remains open.
- [x] Request write-through when renaming encrypted visit files on Windows.
      After syncing each file, use `MoveFileExW` with `MOVEFILE_WRITE_THROUGH`
      in the same folder. Refuse to replace an existing destination. Only
      Unix syncs the folder itself. Power-loss behavior remains unverified.

### Phase 2. Offline transcripts

- [x] Pin multilingual Whisper Base and Small [evaluation files](models/README.md)
      by source revision, byte count and SHA-256. Developers can verify a local
      file offline. Model evaluation and in-app installation remain open.

## After 0.1

The order of these phases is open. Repeat the step 5 checks before each release.

### Phones

Each phone must run the full supported workflow without a computer.

- [ ] Extract the shared Rust core when mobile builds need it.
      Keep microphone, storage, and app lifecycle adapters platform-specific.
- [ ] Launch a minimal build on an iPhone and an Android emulator. Check
      recording on physical Android hardware before release.
- [ ] Keep recording through screen lock and app switching. Provide
      persistent status and a stop control where supported. Test calls and route changes.
      Show any gap and require fresh confirmation if capture stops.
- [ ] Verify that patients can find and delete their files on phones.
- [ ] Measure memory, battery consumption, and heat during transcription.
- [ ] Plan an Android APK for GitHub Releases and an iPhone TestFlight build.

### Model and storage options

- [ ] Offer explicit in-app downloads. Show license, version, source, and disk
      requirements. Verify pinned checksums, resume failed downloads, and
      preserve working installations. Support model selection and removal.
- [ ] Import other compatible models under their own terms. Label them
      separately from tested defaults.
- [ ] Offer configurable retention. Verify that expiry removes audio while
      preserving transcript references and marking playback unavailable.
- [ ] Verify real power loss.

### Summaries, translations, and visit questions

Start summary model comparisons after 0.1. Select open-source defaults
only after checking the exact weights, licenses, and distribution terms.

- [ ] Evaluate quantized GGUF models with llama.cpp. Release Whisper memory
      before loading the summarizer. Compare quality and memory on both
      desktop configurations and on phones. Allow compatible local imports.
- [ ] Extract a plain-language overview, medications, follow-up tasks, and
      questions raised during the visit. Link claims to transcript segments.
      Omit unsupported details and mark uncertainty.
- [ ] Validate structure and references. Check numbers, negation, medication
      changes, conflicting statements, and long visits spanning multiple chunks.
      Compare results with expected facts and the original synthetic audio.
- [ ] Include the required disclaimer in every view and export. Let patients
      flag errors locally and return to the source. Mark summaries outdated
      when the transcript changes.
- [ ] Translate transcripts and summaries in both directions between English
      and Spanish. Keep labeled translations alongside the originals. Review
      translated disclaimers and test numbers, negations, and source links.
- [ ] Answer questions about one visit locally. Cite the original passage and
      timestamp. Test questions the transcript cannot answer and requests for
      medical advice. State uncertainty and decline to advise.

**Ready when** reviewers can trace each claim to its source and the synthetic
suite shows no invented medications, doses, or instructions. Document remaining
errors and limitations. Keep transcript review available on devices where
summarization cannot run reliably.

### Visits and family profiles

- [ ] Support notes before, during, and after visits and timestamped bookmarks.
      Keep patient notes separate from transcript evidence in every view.
- [ ] Import existing audio after a consent acknowledgment. Record its origin.
      Test refusal and verify deletion leaves the external original untouched.
- [ ] Add separate profiles for families and caregivers. Extend questions
      across the selected profile's history. Cite each visit and date.
      Test conflicting evidence and isolation between profiles.

- [ ] Filter by date and optional provider. Add keyword search with an optional
      SQLite index. Rebuild it entirely from visit folders.
- [ ] Remove stale index entries after manual folder changes. Include temporary
      files and index records in deletion tests.
- [ ] Offer text, PDF, transcript, and original audio exports. Require explicit
      action for every export or share. Warn about unencrypted copies.
- [ ] Support encrypted visit archives for backup and manual device transfer.
      Test offline restore on a second device, including duplicate imports
      and profile selection. Never sync automatically.

**Ready when** removing the index loses no visit data and a deleted visit stays
out of search results after a rebuild.

## Decisions still open

- Signing for 0.1. It requires paid accounts. Without it, macOS and Windows
  warn patients about the installer. Decide the budget during step 1.
- The default Whisper model. Turbo remains under evaluation in step 2.
- The oldest supported macOS and Windows versions and processors, and whether
  to support Intel Macs. Decide in step 2.
- The order of work after 0.1.
