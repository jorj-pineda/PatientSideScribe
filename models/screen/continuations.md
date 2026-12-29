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
