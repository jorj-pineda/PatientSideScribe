import unittest

from check_pauses import audit


class PauseTest(unittest.TestCase):
    def test_counts_misses_and_padding_separately(self):
        events = [
            ["first", "exchange", 0, 16000],
            [0, "pause", 16000, 496000],
            [1, "reply", 496000, 500000],
            [2, "pause", 500000, 980000],
            ["last", "exchange", 980000, 996000],
        ]
        result = audit(events, [[0, 20000], [530000, 550000], [980001, 996000]])
        self.assertEqual(result["missed"], [["reply", 1]])
        self.assertEqual(result["partial_samples_removed"], [["exchange", "last", 1]])
        self.assertEqual(result["pause_interiors_kept"], [2])

    def test_rejects_double_counted_audio(self):
        with self.assertRaises(ValueError):
            audit([[0, "reply", 0, 50]], [[0, 25], [20, 50]])


if __name__ == "__main__":
    unittest.main()
