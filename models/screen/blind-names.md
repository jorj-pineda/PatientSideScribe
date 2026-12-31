# Blind AI listening on paired synthetic medication names

Can an independent audio model distinguish the names in the
[pronunciation study](pronunciation.md)? This is an AI transcription
check. Human listening remains open.

## Protocol

Shuffle all 156 WAVs, including the ordinary controls. Assign opaque
IDs, verify hashes and keep the key outside the listener input. Give
[Qwen2-Audio-7B-Instruct](https://huggingface.co/Qwen/Qwen2-Audio-7B-Instruct)
only one waveform and this instruction per request, substituting English
or Mexican Spanish for LANGUAGE.

> Transcribe this LANGUAGE recording verbatim in the language spoken.
> Return only the words you hear. Use [unclear] for unclear speech.
> Do not guess.

Use the [4-bit MLX conversion](https://huggingface.co/mlx-community/Qwen2-Audio-7B-Instruct-4bit/tree/c65570002626f41b4dc08b7b54f42f99f3e82e7f)
offline at temperature zero, with a 128-token limit and no conversation
history. Keep every answer, including blanks and uncertain answers.
Freeze responses before joining to scripts or either Turbo output.

Use the previous exact name and paired contrast checks. Count other
tracked names and inspect the eight adapted Turbo substitutions separately.
Check ordinary controls for inserted names. A matching error does not
establish a mispronunciation. Models can share errors. A listener who
has seen the answers cannot supply an independent blind judgment.

## Results

**Inconclusive for pronunciation.** This listener recovered only five
medication names, all English fluoxetine. On the eight clips where
adapted Turbo substituted one tracked medicine for another, the listener
matched neither the script name nor the substituted name. Its responses
cannot settle whether the recording or the recognizer caused those errors.

| Exact names | English / 72 | Mexican Spanish / 72 |
|---|---:|---:|
| Original Turbo | 28 | 16 |
| Adapted Turbo | 46 | 34 |
| Blind AI listener | 5 | 0 |

The AI listener distinguished neither pair in any of the 12 matched
voice, rate and wording combinations per pair per language. No listener
output contained a different exact name from the 46 tracked medicines
in its language. This narrow check can miss invented words and names
outside the list. One of the five hits changed "write" to "take".
A correct spelling does not imply a faithful sentence.

No tracked medicine appeared on the 12 ordinary controls. All six
English responses contained the scripted sentence, sometimes with a
preamble. Three of six Spanish responses reproduced the sentence after
normalization. Even the ordinary controls show errors in Spanish.

## Audit

I ran MLX Audio 0.6.13 on MacBookPro18,3 with macOS 26.7.3. I checked
the model files against the pinned conversion metadata. The local
listener received 16 kHz mono arrays with English instructions and
no filenames, name list, script or previous transcripts. The operator
knew the earlier results. The listener had no access to them through
the prompt. This was a local AI pass, separate from [Skydive](skydive.md).

All 156 responses were present. Three included an uncertainty marker
and none reached the token ceiling. The response file had SHA-256
`4a7d881c140f9ae99947ce23e146a07dd1086c325d49b3d45d72972e0d131935`
before joining it to the scripts. I verified every WAV against the
earlier input hash. A separate randomized listening page embeds the
same WAVs without answer labels. No human responses were collected.
