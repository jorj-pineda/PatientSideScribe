import tempfile
import unittest
from pathlib import Path

import numpy as np
import soundfile as sf

from speech import has_speech, intervals


class SpeechTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.clip = Path(directory.name) / "synthetic.wav"

    def test_keeps_speech_in_partial_final_frame_and_resets_between_clips(self):
        class Detector:
            def run(self, outputs, inputs):
                signal = inputs["input"][0, 64:]
                state = inputs["state"] + signal.max()
                return np.array([state.max()]), state

        detector = Detector()
        sf.write(self.clip, np.r_[0.25, np.zeros(511), 0.25], 16000)
        self.assertTrue(has_speech(detector, self.clip))
        sf.write(self.clip, np.array([0.25]), 16000)
        self.assertFalse(has_speech(detector, self.clip))
        self.assertTrue(has_speech(detector, self.clip, 0.25))
        sf.write(self.clip, np.zeros(512), 16000)
        self.assertFalse(has_speech(detector, self.clip))

    def test_padding_preserves_source_positions_and_clamps_to_clip(self):
        frames = [(0, 512), (1024, 1536), (96000, 96001)]
        self.assertEqual(intervals(frames, 96001), [(0, 6656), (90880, 96001)])
        self.assertEqual(intervals([], 96001), [])

    def test_merge_limit_applies_after_padding(self):
        end = 512
        boundary = end + 2 * 5120 + 16000
        for gap, count in [(0, 1), (1, 2)]:
            start = boundary + gap
            frames = [(0, end), (start, start + 512)]
            self.assertEqual(len(intervals(frames, 48000)), count)

    def test_rejects_invalid_audio_before_inference(self):
        for samples, rate in [
            (np.zeros(0), 16000),
            (np.zeros(512), 8000),
            (np.zeros((512, 2)), 16000),
        ]:
            with self.subTest(shape=samples.shape, rate=rate):
                sf.write(self.clip, samples, rate)
                with self.assertRaises(ValueError):
                    has_speech(None, self.clip)


if __name__ == "__main__":
    unittest.main()
