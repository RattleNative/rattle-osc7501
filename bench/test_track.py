from pathlib import Path
import unittest
from unittest.mock import Mock

from paired import paired, summary
from track import change, parse


class Output(unittest.TestCase):
    def test_exact_workloads(self):
        header = "workload\toperations\tns/op\tchecksum\n"
        row = "decode\t2\t78\t80\n"
        expected = {"decode": 40}
        self.assertEqual(parse(header + row, 2, expected), ({"decode": 78}, {"decode": 80}))
        for bad in [header, row, header + row * 2, header + row.replace("80", "81"),
                    header + row.replace("78", "0"), header + row.replace("2", "3"),
                    header + row.replace("decode", "other")]:
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                parse(bad, 2, expected)

    def test_only_compare_matching_workloads(self):
        before = {"operations": 10, "checksum": 400, "samples": [10, 40, 10]}
        after = dict(before, samples=[8, 8, 20])
        self.assertEqual(change(after, before), "-20.0%")
        self.assertEqual(change(before, after), "+25.0%")
        for other in [None, dict(before, operations=20), dict(before, checksum=20)]:
            self.assertEqual(change(after, other), "—")

    def test_alternating_pairs_preserve_build_order_and_checksums(self):
        def sample(time, checksum=5):
            return f"workload\toperations\tns/op\tchecksum\ndecode\t1\t{time}\t{checksum}"

        case = ("bench", ["1"], {"decode": None})
        a, b = Path("old"), Path("new")
        run = Mock(side_effect=[sample(t) for t in [7, 5, 4, 8, 9, 6]])
        self.assertEqual(paired(a, b, 3, case, run), {"decode": ([7, 8, 9], [5, 4, 6])})
        self.assertEqual([c.args[0][0].parent for c in run.call_args_list], [a, b, b, a, a, b])
        for mismatch in (1, 2, 3):
            samples = [sample(5)] * 4
            samples[mismatch] = sample(5, 6)
            with self.assertRaisesRegex(ValueError, "checksum"):
                paired(a, b, 2, case, Mock(side_effect=samples))

    def test_regression_requires_size_consistency_and_sample_count(self):
        baseline = [100] * 20
        for old, new in [
            (baseline, [104] * 20),
            (baseline, [120] * 14 + [100] * 6),
            ([100] * 19, [120] * 19),
            (baseline, [80] * 20),
        ]:
            self.assertNotIn("REVIEW", summary("case", old, new))
        with unittest.mock.patch("sys.stderr") as stderr:
            row = summary("case", baseline, [105] * 15 + [100] * 4 + [99], github=True)
            self.assertTrue(row.endswith("+5.0%\t1/20\t15/20\tREVIEW"))
            self.assertIn("::warning", stderr.write.call_args_list[0].args[0])
        for old, new in [([], []), ([1], [2, 3])]:
            with self.assertRaises(ValueError):
                summary("case", old, new)

    def test_simd_disagreement(self):
        data = "workload\toperations\tns/op\tchecksum\nscalar\t2\t10\t9\nvector\t2\t5\t8"
        with self.assertRaisesRegex(ValueError, "SIMD checksum"):
            parse(data, 2, {"scalar": None, "vector": None})


if __name__ == "__main__":
    unittest.main()
