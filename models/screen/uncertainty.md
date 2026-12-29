# Can Turbo tell which audio needs review?

Test whether low token probabilities flag medication spelling and dose
errors without changing transcripts. This is an offline screen. Keep the
[accuracy targets](README.md) and transcript warnings unchanged. A missed
medicine substitution or wrong dose rules out relying on the flag alone.

## Protocol

Repeat [greedy Turbo](README.md) with `-ojf -otxt` on both
[synthetic voice sets](mac-full.md). Verify input hashes and compare
each plain text output with the saved baseline. Use fresh output paths.
Report any differences before interpreting the flags.

Use three fixed rules. A token counts if its ID is below 50257 and it
contains a letter or digit. The score is the smallest reported token
probability in scope. A probability is a decoder score, not a calibrated
estimate that a word is correct.

- **Line 50** flags a segment containing mg, milligrams or miligramos
  when any counted token in that segment scores below 0.50. Ignore case
  and accept a digit immediately before the unit.
- **Line 80** uses the same rule below 0.80.
- **Clip 50** looks anywhere in the exchange below 0.50, including text
  outside the medication sentence. This tests the cost of a broader alert.

Do not consult scripts, the medication lists or the other recognizers
when generating flags. An empty scope gives no alert. Score one alert
per exchange against a mismatch in either exact name or dose with unit.
Count misses by field and check wrong medication substitutions separately.
Report alerts on exchanges where both fields matched, plus controls
without medication. Segment endpoints are candidate replay locations.
An exchange hit does not prove that a particular word was localized.

## Repeat the flag calculation

Pass the JSON file's `transcription` array to this Python function.
Each result is either `None` or a pair of the minimum score and the
segment's millisecond offsets. Ties keep the first segment. In the unit
pattern, the lookbehind excludes a preceding letter.

```python
import re

UNIT = re.compile(r"(?<![^\W\d_])(?:mg|milligrams|miligramos)\b", re.IGNORECASE)


def scores(segments):
    line = clip = None
    for segment in segments:
        for token in segment["tokens"]:
            if token["id"] >= 50257 or not any(c.isalnum() for c in token["text"]):
                continue
            p = token["p"]
            if clip is None or p < clip[0]:
                clip = (p, segment["offsets"])
            if UNIT.search(segment["text"]) and (line is None or p < line[0]):
                line = (p, segment["offsets"])
    return line, clip

```
