# Whisper evaluation files

[The catalog](whisper.json) pins three multilingual whisper.cpp conversions for
English and Spanish evaluation. None has qualified as the default. See the [Turbo screening protocol](screen/README.md). The app does not
download, install, or run these files yet.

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

## Updating a candidate

Check the [converted models](https://huggingface.co/ggerganov/whisper.cpp)
and pin a full commit ID. For each file, compare the Git LFS pointer at
`<source>/raw/<revision>/<file>` with the catalog. Use its `oid sha256`
and `size`. The shorter hashes in the model card are not SHA-256 values.
Recheck every entry when changing the shared revision.

[OpenAI licenses the Whisper weights under MIT](https://github.com/openai/whisper#license).
The conversion repository also lists MIT. If redistributing the weights,
include the [copyright and permission notice](https://github.com/openai/whisper/blob/main/LICENSE).
This repository includes no weights.
