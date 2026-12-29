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
