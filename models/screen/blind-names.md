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
