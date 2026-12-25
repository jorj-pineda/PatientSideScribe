# Patient Side Scribe development roadmap

**Current phase: 1.** Some Phase 0 work remains open. The first usable milestone is a visit patients can record
with consent, transcribe offline, and replay by timestamp. Summaries come later.

Develop macOS and Windows alongside Android and iPhone. Test each milestone on
desktop and phone hardware early. Track readiness per platform so an issue on
one device doesn't block testing elsewhere. Linux is a secondary target.
Each phone must run the full supported workflow locally without a computer.
Ship each feature in English and Spanish, starting with the single-profile MVP.

## Development and testing order

Use the Mac as the primary development machine. Test next on the available
iPhone and Windows laptop. Start Android checks on an emulator and verify
recording on physical hardware before release. This order reflects access to
devices. Release order remains open.

Use Apple Health and Voice Memos as design references for readable visit
details and prominent recording controls. Check large text and dark mode
in both languages. Keep the app free with optional donations and GitHub Sponsors.

## Phase 0. Establish the shared design and privacy rules

- [x] Create the repository and initial project documentation.
- [x] Choose Apache-2.0 for the application.
- [x] Add the Apache-2.0 license text.
- [x] Scaffold the Tauri v2 desktop shell with React, strict TypeScript, and Rust.
- [ ] Extract the shared Rust core when mobile builds need it.
      Keep microphone, storage, and app lifecycle adapters platform-specific.
- [ ] Launch a minimal build on each priority platform. Document available
      test devices, signing requirements, and gaps in hardware coverage.
- [x] Define a versioned visit folder with an opaque ID, consent metadata,
      and audio.
- [ ] Add the timestamped transcript and summary to the visit folder. Track which transcript
      produced each summary so edits or retries can't silently invalidate it.
- [ ] Assign each visit to a profile from the start. Enable app-level encryption
      by default across visit files, temporary data, and the search index.
      Design unlock, recovery, and backup without an account.
      Verify that patients can find, export, and delete their files on phones.
- [x] Display a synthetic visit in English and Spanish on macOS.
- [x] Save, reopen after a restart, and delete one passphrase-encrypted copy of
      the synthetic visit on macOS. This trial format has fixed profile and
      visit IDs, no consent record, and no passphrase recovery.
- [ ] Repeat the encrypted sample workflow on Windows and phones.
- [ ] Localize consent prompts, settings, and error messages. The consent preview
      and current errors are in English and Spanish. Settings do not exist yet.
- [ ] Bundle UI assets locally. Restrict webview permissions and native
      network access. Keep model installation separate from visit processing.
- [x] Add ignore rules for private files, synthetic fixtures, and CI checks
      for Rust tests, Clippy, and the frontend build.

**Ready when** the app opens on the test devices, CI passes, and a synthetic
visit can be saved, reopened, and deleted offline without microphone access.

## Phase 1. Record and recover a visit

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
- [ ] Record with a real microphone on macOS and Windows. Check the permission
      prompt, a refusal, sleep, screen lock, and a disconnected device.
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
- [ ] Check the automatic lock through real sleep and wake.
- [ ] Repeat listing, playback, automatic lock, and deletion in the app on Windows and phones.
- [x] Show recording status and a stop control in the macOS menu bar. Tested with
      a synthetic source while another app was in front.
- [ ] Check the same control in the Windows system tray. The code compiles for
      Windows but has not run there.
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
- [ ] Verify real power loss.
- [ ] Test microphone hardware, device disconnection, and sleep and wake.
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
- [ ] On phones, keep recording through screen lock and app switching. Provide
      persistent status and a stop control where supported. Test calls and route changes.
      Show any gap and require fresh confirmation if capture stops.
- [ ] Keep recordings indefinitely by default. Offer configurable retention.
      Verify that expiry removes audio while preserving transcript references
      and clearly marking playback unavailable.

**Ready when** a synthetic recording survives an interruption up to the last
recoverable audio, and no tested path activates the microphone before consent.

## Phase 2. Deliver the offline transcript MVP

- [x] Pin multilingual Whisper Base and Small [evaluation files](models/README.md)
      by source revision, byte count and SHA-256. Developers can verify a local
      file offline. Model evaluation and in-app installation remain open.
- [ ] Offer explicit downloads and offline imports. Show license, version,
      source, and disk requirements. Verify catalog files against pinned
      checksums, resume failed downloads, and preserve working installations.
      Support model selection and removal.
- [ ] Run whisper.cpp through whisper-rs after recording stops. Show progress,
      allow cancellation, and retry with a different model without losing audio.
- [ ] Link transcript segments to playback. Extend visit browsing and deletion
      to transcripts. Defer live transcription and automatic speaker labels.
- [ ] Compare multilingual Whisper Base and Small on English and Spanish
      synthetic speech with noise, overlapping voices, numbers, and negations.
      Measure errors, peak memory, and time
      relative to audio duration. Target real time or faster for Base on desktop.
- [ ] Test the 8 GB desktop baseline and optional 16 GB configuration.
      Measure phone memory, battery consumption, and heat separately.

**Ready when** a patient can record and transcribe a synthetic visit offline
in either language, reopen it, play audio from a timestamp, and delete it.
Verify this workflow on each platform proposed for release.
Apply the Phase 5 checks before public distribution, including an MVP release.

## Phase 3. Add summaries, translations, and visit questions

Start synthetic model comparisons during Phase 2. Select open-source defaults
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

## Phase 4. Manage visits and family profiles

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

## Phase 5. Verify privacy and safety before each release

- [ ] Audit Tauri capabilities, native dependencies, logs, backup behavior,
      and the model downloader. Document what the app can and cannot control.
- [ ] Monitor network activity during synthetic visits with networking enabled.
      Fail CI on unexpected outbound connections. Repeat the workflow offline.
- [ ] Test encrypted storage, interrupted writes, recovery, and retention.
      Check for plaintext remnants in temporary files and search indexes.
- [ ] Test clean installs, upgrades, model failures, and recovery on each
      release target. Publish measured device limits and known gaps.
- [ ] Obtain external review of consent wording and the summary disclaimer.
      Review synthetic outputs whenever the model or prompt changes.

**Ready when** each release candidate passes the applicable checks and has
documented evidence for its privacy and accuracy claims.

## Phase 6. Package and distribute by platform

- [ ] Prepare macOS and Windows installers, an Android APK for GitHub Releases,
      and an iPhone TestFlight build. Plan signing and distribution per platform.
- [ ] Publish installation instructions, offline setup, a contributor guide,
      release notes, and a tested device list. Verify installation without
      development tools.

**Ready when** a patient can install a released build and complete its advertised
workflow on a supported device.

## Decisions still open

- Choose unlock and recovery methods and platform backup settings.
- Select reference devices and models using bilingual accuracy, memory,
  battery, and latency measurements.
- Set the release order and signing budget.
