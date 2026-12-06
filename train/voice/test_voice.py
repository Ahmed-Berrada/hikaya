"""Checks for the parts of train/voice that need no model:

    python -m unittest discover train/voice
"""

import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from finetune_whisper import language  # noqa: E402
from measure import held_out, load, rate  # noqa: E402


class Samples(unittest.TestCase):
    def test_the_newest_correction_of_a_recording_wins(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            (folder / "samples").mkdir()
            (folder / "samples" / "a.wav").write_bytes(b"RIFF")
            lines = [
                {"audio": "samples/a.wav", "text": "first", "heard": "x"},
                {"audio": "samples/gone.wav", "text": "missing audio", "heard": "x"},
                {"audio": "samples/a.wav", "text": "second", "heard": "x"},
            ]
            (folder / "samples.jsonl").write_text("\n".join(json.dumps(l) for l in lines) + "\n")
            samples = load(folder)
            self.assertEqual([s["text"] for s in samples], ["second"])

    def test_the_held_out_samples_are_always_the_same_tenth(self):
        names = [{"audio": f"samples/handy-{i}.wav"} for i in range(2000)]
        first = [held_out(s) for s in names]
        self.assertEqual(first, [held_out(s) for s in names])
        self.assertTrue(150 < sum(first) < 250)

    def test_the_rate_counts_words_not_case_or_punctuation(self):
        wer, words = rate([("Send it to Ahmed.", "send it to a med")])
        self.assertEqual(words, 4)
        self.assertAlmostEqual(wer, 2 / 4)
        self.assertEqual(rate([("Bonjour, ça va ?", "bonjour ça va")])[0], 0)


class Language(unittest.TestCase):
    def test_french_and_english_are_told_apart(self):
        self.assertEqual(language("Je préfère dicter avec Hikaya, c'est plus rapide."), "fr")
        self.assertEqual(language("I dictate my emails with Hikaya every morning."), "en")


if __name__ == "__main__":
    unittest.main()
