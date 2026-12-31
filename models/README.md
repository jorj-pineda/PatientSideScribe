# Whisper evaluation files

[The catalog](whisper.json) pins three multilingual whisper.cpp conversions for
English and Spanish evaluation. None has qualified as the default.
See the [Turbo screening protocol](screen/README.md).

The app can [import](../README.md#add-the-transcription-model) `large-v3-turbo` from a
local file and use it to transcribe. It refuses Base and Small. The app does not download models.
The build includes this catalog, so a changed entry takes effect only in a new build.
[models.rs](../src-tauri/src/models.rs) checks the size and SHA-256 during import and
again each time the app loads the model. Whisper gets the same bytes that passed the check.

If you already have a local candidate, run one of these commands from the
repository root with Node.js 22.12 or newer. Replace the example path with yours.

```sh
node models/verify.mjs base "/path/to/ggml-base.bin"
node models/verify.mjs small "/path/to/ggml-small.bin"
node models/verify.mjs large-v3-turbo "/path/to/ggml-large-v3-turbo.bin"
```

The command reads the file locally and compares its byte count and SHA-256
with the catalog. Exit status 0 means a match, 1 means a mismatch or read
failure, and 2 means invalid arguments. A match verifies file identity only.
The byte count describes the model file alone, not runtime memory or space
for temporary files.

To test an import with the real file, run this from the repository root. It copies the
model to a temporary folder, so it needs 1.6 GB of free space. It only reads your file.

```sh
PSS_TURBO_MODEL="/path/to/ggml-large-v3-turbo.bin" cargo test \
  --manifest-path src-tauri/Cargo.toml --bin patient-side-scribe \
  models::tests::imports_the_real_model -- --exact --ignored
```

## Test transcription

This test saves two temporary encrypted visits. Each has a synthetic clip, five seconds of
damaged audio, and a clip in the other language. The test runs the real model through the app's library
code and reads each saved transcript back after locking and unlocking the visit. It also locks
and deletes a visit during a step, and prints the text. It needs
two 16 kHz mono WAV files of up to five seconds and about 4 GB of free memory.
It only reads your files.

```sh
PSS_TURBO_MODEL="/path/to/ggml-large-v3-turbo.bin" \
PSS_ENGLISH_WAV="/path/to/english.wav" \
PSS_SPANISH_WAV="/path/to/spanish.wav" \
cargo test --manifest-path src-tauri/Cargo.toml --bin patient-side-scribe \
  whisper::tests::transcribes_a_synthetic_visit_with_the_real_model -- --exact --ignored --nocapture
```

On December 30, 2026, it passed on a MacBook Pro with an M1 Pro and macOS 26.7.3.
Two clips of about four seconds took 10 to 12 seconds with a chosen language and 19 to
20 seconds with detection, including loading the model. Memory peaked at 3.7 GB. These clips
check the timing of lines and gaps. They say nothing about accuracy or the speed of a
long visit. With English chosen, the model translated the Spanish clip into English.

## Test the overlapping voices model

[overlap.json](overlap.json) pins one optional model, an ONNX conversion of
[pyannote segmentation 3.0](https://huggingface.co/pyannote/segmentation-3.0). Verify a local file with
`node models/verify.mjs pyannote-segmentation-3.0 "/path/to/model.onnx"`.

[overlap.rs](../src-tauri/src/overlap.rs) runs it on the CPU with tract. It hears 10 seconds at a
time in steps of 5 seconds and marks a moment when the chance of two voices is at least
one half for 12 frames, about 0.2 seconds. It never joins audio across a gap.

This test imports the real file into a temporary folder and runs it on two 16 kHz mono WAV files. It fails
unless it marks the first, where voices overlap, and marks nothing in the second, where people
take turns.

```sh
PSS_OVERLAP_MODEL="/path/to/model.onnx" \
PSS_OVERLAP_WAV="/path/to/overlap.wav" \
PSS_TURNS_WAV="/path/to/turns.wav" \
cargo test --manifest-path src-tauri/Cargo.toml --bin patient-side-scribe \
  overlap::tests::the_real_model_tells_overlapping_voices_from_turns -- --exact --ignored --nocapture
```

To run both real models on an encrypted synthetic visit with a gap, add `PSS_TURBO_MODEL` and use
`whisper::tests::marks_overlapping_voices_in_a_synthetic_visit_with_the_real_models`. The clips can
last up to 10 seconds. The test also checks that the text is the same with and without the check.

On December 30, 2026, both passed on a MacBook Pro with an M1 Pro, using synthetic clips `011.wav` (overlap) and `024.wav`
(turns). The model marked 1.887 to 3.473 seconds in the first and nothing in the second. Two clips say
nothing about accuracy in a real visit. The check has not run on Windows.

## Measure an hour of audio

This test joins the 96 synthetic clips of the [two-voice screen](screen/mixed.md) into one encrypted
visit of exactly 3,600 seconds and transcribes it with detected languages. It runs only on macOS.
It checks each clip against [mixed-counts.csv](screen/mixed-counts.csv). It fails if the saved transcript
has a gap or a pause of 30 seconds. It prints times, memory, counts, and digests, but no text.

Set `PSS_CHECK_OVERLAP` to `on` or `off`. Run the test once per process, because the peak covers the
whole process. Close other heavy programs first. For a short trial, set `PSS_HOUR_SECONDS=60`.

```sh
PSS_TURBO_MODEL="/path/to/ggml-large-v3-turbo.bin" \
PSS_OVERLAP_MODEL="/path/to/model.onnx" \
PSS_VOICES="/path/to/clips" \
PSS_CHECK_OVERLAP=off \
cargo test --release --locked --manifest-path src-tauri/Cargo.toml --bin patient-side-scribe \
  whisper::tests::hour::measures_an_hour_of_synthetic_voices_with_the_real_models \
  -- --exact --ignored --nocapture
```

The time runs from the start of the job, including checking and loading the models, until the
encrypted transcript is saved. `peakRssBytes` leaves out memory that macOS compressed or moved to disk.
`peakFootprintBytes` includes it, so compare that number with a computer's memory.

On December 31, 2026, the test ran once each way on a MacBook Pro with an M1 Pro, 16 GB of memory, and
macOS 26.7.3. Other programs were compiling at the same time, and far more of them during the second run.

| Check | Time | Peak RSS | Peak footprint | Marks |
|---|---|---|---|---|
| Off | 1,448.9 s | 3.93 GB | 3.92 GB | None |
| On | 2,575.5 s | 3.81 GB | 3.96 GB | 272 |

Both runs took less time than the recording lasts and saved the same text and times. **They do not show
how much time the check adds.** That needs repeated runs on a quiet computer. These numbers
say nothing about a computer with 8 GB of memory, and the test does not measure accuracy.

## Updating a candidate

Check the [converted models](https://huggingface.co/ggerganov/whisper.cpp)
and pin a full commit ID. For each file, compare the Git LFS pointer at
`<source>/raw/<revision>/<file>` with the catalog. Use its `oid sha256`
and `size`. The shorter hashes in the model card are not SHA-256 values.
Recheck every entry when changing the shared revision. For Turbo, also update the
download link in the main README and the expected values in `models.rs`.

[OpenAI licenses the Whisper weights under MIT](https://github.com/openai/whisper#license).
The conversion repository also lists MIT. If redistributing the weights,
include the [copyright and permission notice](https://github.com/openai/whisper/blob/main/LICENSE).
The overlapping voices model is also MIT, Copyright (c) 2022 CNRS, and needs
[its notice](https://huggingface.co/pyannote/segmentation-3.0/blob/main/LICENSE).
This repository includes no weights.
