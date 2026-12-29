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
