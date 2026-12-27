# Short prompts and pauses inside synthetic visits

Keep the [approved thresholds and scoring rules](README.md). Use every
clip. Compare no prompt, the original prompt and a fixed eight-name prompt
in [English](short-en.txt) and [Mexican Spanish](short-es.txt). The short
list includes six scripted names and two absent names. Track citalopram
even though the short list omits it. Compare those same six names across
all settings. This is an exploratory rerun on familiar scripts.

## Continuous audio

For each language, join ten alternating clear and simulated room exchanges,
each followed by 30 seconds without speech, a separate synthetic “No” and
another 30 seconds without speech. End with one more exchange. Alternate
silence and stationary noise. Alternate the two reply voices and test each
at full level and 20 dB quieter. Preserve sample positions.

Run unprompted Turbo on the whole recording and on speech intervals.
Keep a frame at probability 0.5 or higher, pad both ends by 320 ms and
merge padded intervals separated by at most one second. Never join audio
across discarded pauses. Count missed replies separately from replies the
recognizer drops. Check for spurious intervals inside pauses, lost exchanges
and timestamp drift. A missing reply is a failure even if other metrics pass.

## Audit a synthetic visit

Use the [speech check environment](README.md#run-the-speech-check). Label
each source block before concatenating. Save a JSON array of rows in
playback order. Each row holds a label, a kind (`exchange`, `pause` or
`reply`), the first sample and the exclusive end sample. Start at zero,
use 16 kHz mono audio and include every sample exactly once.

```sh
python speech.py --intervals silero.onnx visit.wav > intervals.json
python check_pauses.py events.json intervals.json
```

A missed event retained zero samples. A partial event needs inspection
because padding at the end of a synthesized line can be silent. The pause
check ignores the first and last second of each 30-second pause. Check the
detector separately from the transcript. A retained “No” may still be
omitted, repeated or changed by the recognizer.

## Follow-up checks

After the 0.5 run, repeat the detector with `--threshold 0.25` and
`--threshold 0.1`. These are exploratory settings on the same recordings.
They do not change the accuracy targets. Compare the number of missing
replies and the number of pauses that retain audio in their interiors.
