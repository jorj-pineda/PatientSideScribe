# Medication spelling during Turbo decoding

Test whether a preference for finishing a medication name improves
spelling without adding a medicine or changing a dose or negation.
Keep the unmodified transcripts. Write each experimental decode separately
and never use it to correct a transcript.

## Protocol

Run [greedy Turbo](README.md) on both [full voice sets](mac-full.md)
with no prompt or speech filter. Use the existing lists for
[English](en.txt) and [Mexican Spanish](es.txt). Each list contains
30 scripted names and six absent controls. Ten scripted names per
language stay off the list.

Use the whisper.cpp logits filter before greedy selection. Read the
unfinished word after the last space or special token. Fold ASCII
capitals to lowercase. Require at least three bytes and exactly one
matching name. If the word is a proper prefix, tokenize the remaining
suffix and add 2 to the first token's logit. Leave every alternative
available. Do not boost a word start, number or separator. Reset the
filter for each clip. Keep this setting fixed across all inputs.

Verify that zero boost reproduces saved outputs before scoring. Compare
exact spelling on and off the list. Inspect changes in both directions,
including new medication substitutions, numbers, negations, silence
and short replies. Use the [corrected number check](mac-full.md#scoring).
Keep the experiment outside the app unless all approved targets pass.

## Why the setting fails

Reject this setting. In clear Mexican Spanish from Piper, the filter
turned "Citalopam" on 015 and "citalopran" on 079 into **citalopram**.
Both scripts say **escitalopram**. The original spellings were already
wrong. The new outputs exactly name a different medication.

The same condition gained two correct spellings, carvedilol on 003 and
losartán on 046. A count of correct words alone hides the substitutions.
In simulated room noise, Piper lost two correct names on 033 and 139
and gained one on 048.

Both citalopram and escitalopram appear on the Spanish list. Once the
decoder starts with "cita", only citalopram fits that prefix. The
filter checks spelling without establishing which medicine was spoken.
This is a failure against the script. The [Skydive AI comparison](skydive.md)
does not establish how a human would hear those synthetic voices.

## Paired results

Each cell gives **original / filtered**. Each English row covers 153
exchanges and each Mexican Spanish row covers 151. Substitutions count
an exact match to another tracked name among 46 per language. This
cannot rule out all invented names.

| Language | Voices | Audio | Word error | Correct names | Substitutions |
| --- | --- | --- | ---: | ---: | ---: |
| English | macOS | Clear | 1.08% / 0.95% | 107 / 113 | 0 / 0 |
| English | macOS | Room | 2.32% / 2.21% | 80 / 86 | 0 / 0 |
| English | Piper | Clear | 1.69% / 1.45% | 88 / 96 | 0 / 0 |
| English | Piper | Room | 2.49% / 2.25% | 67 / 75 | 0 / 0 |
| Spanish | macOS | Clear | 2.99% / 2.92% | 98 / 101 | 1 / 1 |
| Spanish | macOS | Room | 7.26% / 7.18% | 58 / 60 | 1 / 1 |
| Spanish | Piper | Clear | 4.95% / 4.88% | 92 / 94 | 2 / 4 |
| Spanish | Piper | Room | 6.08% / 6.13% | 79 / 78 | 2 / 2 |

Of 1,216 exchanges, 48 changed. Of those, 36 gained an exact name,
two lost one and ten still missed it. The two new substitutions are
among those ten. English gained 28 correct names and Spanish gained
six net. None of the 296 exchanges with names outside the list gained
or lost an exact match. No condition reached the medication target.

The dose, day and negation checks stayed the same for every exchange.
Existing errors remain, including 440 mg for 40 mg on macOS English
room 074. The 160 short controls and 80 non-speech outputs matched
the originals byte for byte. Turbo still added 40 English and 20
Spanish words per ten minutes without speech.

## Verification

On MacBookPro18,3 running macOS 26.7.3, the local test used the original
whisper.cpp libraries and Turbo weights. Setting the boost to zero
reproduced all 24 sampled outputs byte for byte. Each language and voice
set contributed clear 000 and 015, room 074, quiet 010, question 5 and
silent 1. Each of the 1,456 experimental inputs matched its saved hash.
All outputs were present. We reviewed the text differences on all 48
changed exchanges. This test covers a single boost setting on repeated
synthetic scripts. It does not establish accuracy on new visits.
