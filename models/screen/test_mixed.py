import unittest

from mixed import cases
from score_mixed import measure, words

EN = dict(text="The card says escitalopram, fifteen milligrams.",
          name="escitalopram", lang="en", frame=0)
ES = dict(text="No escribí fluoxetina, quince miligramos.",
          name="fluoxetina", lang="es", frame=1)


class MixedTest(unittest.TestCase):
    def test_design(self):
        pairs = list(cases())
        self.assertEqual(len(set(pairs)), 48)
        for _, a, b in pairs:
            self.assertNotEqual(a.split("-")[1], b.split("-")[1])
            i, j = int(a[-2:]), int(b[-2:])
            self.assertNotEqual(i // 6, j // 6)
            self.assertNotEqual(i % 6, j % 6)

    def test_both_lines(self):
        result = measure([EN, ES], "The card says escitalopram 15mg. No escribi fluoxetina 15 mg.")
        self.assertEqual(result, dict(words=11, errors=0, best=0, names=2,
                                      both=1, doses=2, negative=1))

    def test_reverse_order_and_omission(self):
        reversed_lines = measure([EN, ES], ES["text"] + " " + EN["text"])
        self.assertGreater(reversed_lines["errors"], 0)
        self.assertEqual(reversed_lines["best"], 0)
        missing = measure([EN, ES], EN["text"])
        self.assertEqual(missing["best"], len(words(ES["text"])))
        self.assertEqual(missing["negative"], 0)

    def test_misheard_name_and_dose(self):
        result = measure([EN, ES], "Citalopram 1.5mg. No escribir fluoxetina 15.000 mg.")
        self.assertEqual(result["names"], 1)
        self.assertEqual(result["both"], 0)
        self.assertEqual(result["doses"], 0)
        self.assertEqual(result["negative"], 0)

    def test_silence(self):
        result = measure([EN, ES], "")
        self.assertEqual(result["errors"], result["words"])
        self.assertEqual(result["names"], 0)


if __name__ == "__main__":
    unittest.main()
