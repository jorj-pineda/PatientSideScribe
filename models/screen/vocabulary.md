# Does the medication list help across voices?

Repeat the [Piper prompt](results.md) with [macOS voices](mac-full.md).
For each language take the first script in reference order for each of
40 distinct medicines, once clear and once with room noise. Pair the same
IDs across both voice sets. Use all 20 quiet clips per language, counting
identical files only once per language. Keep empty and repetitive results.

Use the [fixed vocabulary and greedy settings](README.md) without a speech
gate. Compare against saved unprompted Turbo. Reuse the original Piper
prompted outputs after checking the command and audio. Check exact names
inside and outside the list, other tracked medicines, dose and interval,
negation, word error and words on silence or noise. Keep the approved
limits for each language and condition. A failure rules out the prompt.
A pass on this subset would still need the full screen.
