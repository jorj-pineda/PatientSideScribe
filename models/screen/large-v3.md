# Full Whisper Large-v3 on the Turbo clips

Test whether full Large-v3 meets the [approved thresholds](README.md)
in English and Mexican Spanish. Keep Turbo as the comparison model if
Large-v3 misses any target. Neither model ships based on synthetic tests.

Use [ggml-large-v3.bin](https://huggingface.co/ggerganov/whisper.cpp/blob/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3.bin)
from the MIT-licensed whisper.cpp model repository. Verify 3095033483 bytes
and SHA-256 `64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2`.

Reproduce the [greedy baseline](README.md#compare-one-synthetic-clip)
with only the model file changed. Verify all 648 hashes. Use the same
whisper.cpp release build with Metal, explicit language, no prompt,
no translation and no temperature fallback. Run one pass per clip.
Keep empty and repeated text. Missing outputs invalidate the run.

Compare the saved [Turbo results](results.md) with the same scorer.
Check individual dose changes even when totals match. Count raw output
on silence and noise before applying any speech filter. Score the 80
[short reply controls](context.md) separately with three threads as in
the original run.
