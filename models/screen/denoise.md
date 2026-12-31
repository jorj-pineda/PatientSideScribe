# Does noise reduction help Turbo?

Use the [same 320 synthetic exchanges](vocabulary.md) and 40 shared
silence and noise controls. Compare unprompted greedy Turbo on the
originals with one fresh run on filtered copies. Keep the [same settings
and targets](README.md). No speech gate, trimming or transcript edits.
Keep empty and repetitive outputs. Missing pairs invalidate the run.

Test one moderate spectral subtraction filter. Estimate stationary noise
from the quietest portions of each clip at each frequency. Limit attenuation
to 12 dB to retain quiet sounds. Apply it to clear speech too, since the app
would not know which recording conditions to expect.

Use this function on mono 16 kHz signed 16-bit samples with NumPy as np
and scipy.signal as signal. The 512-sample Hann window advances 128
samples at a time. Restore the original sample count after reconstruction.

```python
def reduce_noise(samples):
    _, _, z = signal.stft(samples.astype(float), fs=16000,
                          nperseg=512, noverlap=384)
    power = abs(z) ** 2
    noise = np.quantile(power, 0.2, axis=1, keepdims=True)
    gain = np.sqrt(np.maximum(10 ** (-12 / 10), 1 - noise / np.maximum(power, 1e-20)))
    _, audio = signal.istft(z * gain, fs=16000, nperseg=512, noverlap=384)
    return np.clip(np.rint(audio[:len(samples)]), -32768, 32767).astype(np.int16)
```

Score exact medication names, other tracked medicines, doses with units,
intervals, negations, word errors and invented words on controls. Report
gains and losses separately. Any failed target rules out using this
configuration. Passing this sample would still require the full screen.

## Results

**Leave this filter off.** It lost a Spanish negation and four correct
medication spellings while fixing two. All six spelling changes occurred
in simulated room audio. Overall word error fell slightly in both
languages, hiding those losses.

On MacBookPro18,3 running macOS 26.7.3, I used NumPy 2.5.5 and SciPy 1.18.1.
I verified the model and original audio hashes, checked all 360 output
lengths and matched the 320 unfiltered speech scores to the previous run.
The filter changed samples in 150 of 160 clear clips, every room clip
and all 20 noise clips. Silent audio stayed silent. The median reduction
in noise-only RMS level was about 1 dB in each language. This was a
mild filter despite its 12 dB limit per frequency bin.

Each cell shows original / filtered. Counts are correct out of 80,
combining 40 macOS and 40 Piper exchanges. Pairs require both dose with
unit and interval in days. Negations use the earlier phrase check.

| Language | Audio | Names | Dose | Days | Pairs | Negation | Word error % |
|---|---|---:|---:|---:|---:|---:|---:|
| English | Clear | 53 / 53 | 79 / 79 | 80 / 80 | 79 / 79 | 80 / 80 | 1.37 / 1.37 |
| English | Room | 38 / 39 | 80 / 80 | 80 / 80 | 80 / 80 | 80 / 80 | 2.49 / 2.40 |
| Mexican Spanish | Clear | 50 / 50 | 77 / 77 | 75 / 75 | 72 / 72 | 74 / 74 | 3.90 / 3.66 |
| Mexican Spanish | Room | 36 / 33 | 80 / 80 | 75 / 75 | 75 / 75 | 68 / 67 | 6.49 / 6.45 |

- In Piper Spanish room037 the script and original transcript both read
  "No tomé otra pastilla." The filtered output read "Lo tomé otra pastilla."
- English gained gabapentin and montelukast on Piper and lost glipizide
  on macOS. Spanish lost ibuprofeno on macOS and amoxicilina and
  fluoxetina on Piper. Neither run produced another exact tracked
  medicine in this sample.
- Ten minutes of silence and noise per language produced 40 English and
  20 Spanish words in both runs. Both exceeded the five-word limit.
  No control contained an exact tracked medication name.

These results cover one filter on repeated synthetic scripts. They do
not establish how other filters or real visits would perform.
