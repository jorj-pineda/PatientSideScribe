# Does the medication list help across voices?

Repeat the [Piper prompt](results.md) with [macOS voices](mac-full.md).
For each language take the first script in reference order for each of
40 distinct medicines, once clear and once with room noise. Pair the same
IDs across both voice sets. Use all 20 quiet clips per language, counting
the same control ID only once across voice sets. Keep empty and repetitive results.

Use the [fixed vocabulary and greedy settings](README.md) without a speech
gate. Compare against saved unprompted Turbo. Reuse the original Piper
prompted outputs after checking the command and audio. Check exact names
inside and outside the list, other tracked medicines, dose and interval,
negation, word error and words on silence or noise. Keep the approved
limits for each language and condition. A failure rules out the prompt.
A pass on this subset would still need the full screen.

## How to repeat the sample

On MacBookPro18,3 running macOS 26.7.3, I verified the Turbo checksum,
the audio hashes and the prompt arguments. I used the same whisper.cpp
release and flags as the [single clip example](README.md#compare-one-synthetic-clip).
Select the same zero-based IDs for Piper and macOS within each language.

```python
first = {}
for index, script in enumerate(scripts):
    first.setdefault(script["drug"], index)
assert len(first) == 40
clips = [f"{condition}{i:03}" for condition in ("clear", "room") for i in first.values()]
```

Each voice set contributes 30 listed and ten unlisted names per condition.
The prompt also includes six names absent from the scripts. The check for
other medicines covers exact normalized matches to the 46 tracked names.
It can miss misspellings and medicines outside this vocabulary.

## Results

**Leave the list off.** It improved spelling in both languages, but every
group missed the medication target. One prompted clip contained a different
tracked name. The prompt also produced long repetitions over noise.

I ran 160 fresh prompted macOS exchanges and 40 quiet controls. I paired
them with saved outputs as planned. All 320 speech pairs were complete.
Each cell shows unprompted / prompted. Counts are correct out of 40.
Pairs require both dose with unit and interval in days.

| Voice and language | Audio | Names | Dose | Days | Pairs | Negation | Word error % |
|---|---|---:|---:|---:|---:|---:|---:|
| macOS English | Clear | 28 / 34 | 40 / 40 | 40 / 40 | 40 / 40 | 40 / 40 | 1.16 / 0.50 |
| macOS English | Room | 22 / 27 | 40 / 40 | 40 / 40 | 40 / 40 | 40 / 40 | 2.16 / 1.58 |
| macOS Spanish | Clear | 26 / 29 | 37 / 38 | 40 / 40 | 37 / 38 | 38 / 37 | 2.78 / 2.41 |
| macOS Spanish | Room | 14 / 21 | 40 / 40 | 40 / 40 | 40 / 40 | 29 / 30 | 6.40 / 6.22 |
| Piper English | Clear | 25 / 28 | 39 / 39 | 40 / 40 | 39 / 39 | 40 / 40 | 1.58 / 1.24 |
| Piper English | Room | 16 / 25 | 40 / 40 | 40 / 40 | 40 / 40 | 40 / 40 | 2.82 / 1.33 |
| Piper Spanish | Clear | 24 / 31 | 40 / 40 | 35 / 35 | 35 / 35 | 36 / 36 | 5.01 / 5.38 |
| Piper Spanish | Room | 22 / 23 | 40 / 40 | 35 / 35 | 35 / 35 | 39 / 39 | 6.59 / 5.01 |

| Language | Listed / 120 | Unlisted / 40 | Names fixed | Previously correct names lost |
|---|---:|---:|---:|---:|
| English | 61 / 84 | 30 / 30 | 26 | 3 |
| Mexican Spanish | 66 / 83 | 20 / 21 | 22 | 4 |

In macOS Spanish clear015 the script says "escitalopram". Turbo wrote
"es Italopram" without the list and "es citalopram" with it. Both missed
the target. Only the latter contains a different tracked name. This was
the only such match in this subset. The [larger Piper run](results.md)
includes substitutions on other IDs.

The negation check uses phrase matching. In macOS clear034 it penalized
"no sentí mareo" for singular wording even though the negative remained.
In room030 the prompt restored "no me dolió" from "no me durmió".

The quiet inputs and outputs matched byte for byte across voice sets.
Each language includes ten repeated silent clips and ten noise clips,
30 seconds each. English rose from 40 to 680 words and Spanish from 20
to 613, counting repetitions. Neither setting produced an exact tracked
medicine on these controls. Both exceeded the limit of five words per
ten minutes. This test used no speech filter.

These synthetic scripts repeat across voices and conditions. They cannot
establish accuracy on real visits or rule out other invented content.
