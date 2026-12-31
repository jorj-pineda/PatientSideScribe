import unittest

from answers import outcome


class AnswerTest(unittest.TestCase):
    def test_accepts_spoken_answers_with_or_without_questions(self):
        self.assertEqual(outcome("¿Trajo el diario? ¡Sí!", "es"), "positive")
        self.assertEqual(outcome("No.", "en"), "negative")

    def test_does_not_infer_a_reply(self):
        self.assertEqual(outcome("Did anything change?", "en"), "absent")
        self.assertEqual(outcome("North", "es"), "absent")
        self.assertEqual(outcome("No sé.", "es"), "ambiguous")
        self.assertEqual(outcome("Yes, no.", "en"), "ambiguous")
        self.assertEqual(outcome("No. I forgot.", "en"), "ambiguous")


if __name__ == "__main__":
    unittest.main()
