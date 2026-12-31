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

## Results

Keep these rules out of the app. Line 80 caught all six tracked
substitutions but missed nine of 13 dose or unit mismatches. It also
flagged 541 of 665 exchanges with a matching name and dose.

Each cell counts flagged clips over eligible clips. The first two
columns of counts partition 1,216 exchanges. A mismatch means either
field failed. The next two columns overlap with the first. Controls
include short replies and non-speech clips. A matching name and dose
does not imply the rest of the transcript was correct.

| Language | Rule | Mismatch | Both match | Dose or unit mismatch | Other tracked medicine | Controls |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| English | Line 50 | 202/270 | 104/342 | 3/4 | None present | 0/120 |
| English | Line 80 | 264/270 | 314/342 | 3/4 | None present | 0/120 |
| English | Clip 50 | 212/270 | 115/342 | 3/4 | None present | 50/120 |
| Mexican Spanish | Line 50 | 174/281 | 83/323 | 1/9 | 3/6 | 0/120 |
| Mexican Spanish | Line 80 | 255/281 | 227/323 | 1/9 | 6/6 | 0/120 |
| Mexican Spanish | Clip 50 | 214/281 | 163/323 | 8/9 | 5/6 | 61/120 |

## What the alerts missed

- Nine dose mismatches had no recognized unit. These include "miliramos"
  on macOS Spanish clear 018 and singular "milligram" on Piper English
  room 089. A failed unit match need not mean a changed quantity.
  Raising the threshold cannot flag a segment the rule never examines.
- All three rules flagged the exchanges containing 440 mg for 40 mg,
  15 mg for 50 mg and "5.080 miligramos" for 80 mg. On Piper English
  clear 044 the wrong "15" token scored 0.843. The medication name
  contained a token at 0.421. The alert did not identify the wrong number.
- Line 80 missed 28 of 547 name mismatches. Six lacked a recognized
  unit and 22 had line scores at or above 0.80. Clip 50 missed the
  citalopram substitution on Piper Spanish room 148 at 0.512.
- Clip 50 caught 11 of 13 dose or unit mismatches but also flagged
  111 of 240 controls without a medication.

On MacBookPro18,3 running macOS 26.7.3, all 1,456 text files matched
the saved Turbo outputs byte for byte. We checked all 4,368 decisions
against the token arrays. These repeated synthetic scripts and six
tracked substitutions cannot establish reliability on real visits.
Keep the warning beside every transcript. Never use the absence of a
flag to imply that a medication or dose is correct.
