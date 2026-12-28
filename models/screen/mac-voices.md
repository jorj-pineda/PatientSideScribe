# Does changing synthetic voices change recognition?

Repeat the 39 scripts from the [Skydive study](skydive.md) with local
macOS speech synthesis. Compare each recognizer with its own Piper
outputs. The earlier Skydive AI responses apply only to Piper audio.
Neither set has independent human listening results.

## Method

Use the default rate of `say` on MacBookPro18,3 running macOS 26.7.3.
Map the original US English voice slots to Samantha and US English Eddy.
Map the Mexican Spanish slots to Paulina and Mexican Spanish Eddy.
Keep speaker assignments and scripts, including the ten sentences
that contrast two names or doses. Resample mono audio to 16 kHz.

For the five full exchanges, insert 3,000 silent samples after each
sentence and scale each file to a peak of 0.85. For short replies, use
half a second of silence before and after the answer. Keep the original
quiet replies at one tenth amplitude. Replace the negative answer with
equal-length silence on each silent control.

Run [Turbo](README.md), [full Large-v3](large-v3.md) and
[Parakeet](parakeet.md) once per clip with their earlier settings.
Keep all results and use the same exact name, dose with unit and
[reply checks](answers.py). Count silent controls separately. No
model selection or target changes follow from this small set.
