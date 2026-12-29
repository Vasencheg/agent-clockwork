import unittest

from clock import in_words


class InWords(unittest.TestCase):
    def test_on_the_hour(self):
        self.assertEqual(in_words(15, 0), "three o'clock")

    def test_midnight_and_noon_are_twelve(self):
        self.assertEqual(in_words(0, 0), "twelve o'clock")
        self.assertEqual(in_words(12, 0), "twelve o'clock")

    def test_past_and_to(self):
        self.assertEqual(in_words(15, 1), "1 minute past three")
        self.assertEqual(in_words(15, 30), "half past three")
        self.assertEqual(in_words(15, 45), "a quarter to four")

    def test_the_last_minutes_of_the_day(self):
        self.assertEqual(in_words(23, 50), "10 minutes to twelve")


if __name__ == "__main__":
    unittest.main()
