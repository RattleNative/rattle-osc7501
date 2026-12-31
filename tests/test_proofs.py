import unittest

from proofs import ROOT, mutations, subset


class ProofSuite(unittest.TestCase):
    def test_shards_cover_each_mutation_once(self):
        cases = mutations()
        self.assertEqual(subset(cases, 1, 1), cases)
        split = [case for i in range(1, 4) for case in subset(cases, i, 3)]
        self.assertCountEqual(split, cases)
        self.assertEqual(len(set(split)), len(cases))
        for path, old, new, diagnostic in cases:
            with self.subTest(path=path, old=old):
                self.assertEqual((ROOT / "osc7501" / path).read_text().count(old), 1)
                self.assertNotEqual(old, new)
                self.assertTrue(diagnostic)

    def test_reject_empty_or_invalid_shards(self):
        for index, total in [(0, 3), (4, 3), (1, 0), (1, 4)]:
            with self.assertRaises(ValueError):
                subset([1, 2, 3], index, total)


if __name__ == "__main__":
    unittest.main()
