# Whisper evaluation files

[The catalog](whisper.json) pins three multilingual whisper.cpp conversions for
English and Spanish evaluation. None has qualified as the default.
See the [Turbo screening protocol](screen/README.md).

The app can [import](../README.md#add-the-transcription-model) `large-v3-turbo` from a
local file. It refuses Base and Small. The app does not download models or run them yet.
The build includes this catalog, so a changed entry takes effect only in a new build.
[models.rs](../src-tauri/src/models.rs) checks the size and SHA-256 during import and
again each time the app opens the model.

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
This repository includes no weights.
