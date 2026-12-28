# Full screen with macOS voices

Check whether the [39-clip findings](mac-voices.md) hold across the
[original scripts](results.md). Apply the [approved targets](README.md)
in each language and condition separately. Retain Turbo as the comparison
baseline unless a candidate meets every target.

## Protocol

Use the same four macOS voices and speaker assignments as the smaller
study. Cache each sentence by voice and text. Render 153 US English and
151 Mexican Spanish exchanges as 16 kHz mono. For each exchange, save
clear audio and a second copy with simulated reflections and colored
noise at 15 dB signal-to-noise ratio. Use the same simulation recipe as
Piper. Different durations change the exact noise samples.

Reuse the 40 original silence and noise files. Run 40 additional short
controls per language with the [original reply design](context.md).
Include isolated negative replies, questions with negative or positive
answers and questions followed by silence. Attenuate replies at indices
1, 2, 5, 6 and 9 by 20 dB.

Verify audio hashes before each run. Use one unprompted greedy pass
without a speech filter. Keep the earlier settings for [Turbo](README.md),
[Large-v3](large-v3.md) and [Parakeet](parakeet.md). Whisper uses the
script language. Parakeet detects it. Retain empty and repetitive output.
Missing files invalidate the run. Check individual errors against the
scripts and compare with saved Piper outputs.
