import unittest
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

    def test_simd_disagreement(self):
        data = "workload\toperations\tns/op\tchecksum\nscalar\t2\t10\t9\nvector\t2\t5\t8"
        with self.assertRaisesRegex(ValueError, "SIMD checksum"):
            parse(data, 2, {"scalar": None, "vector": None})


if __name__ == "__main__":
    unittest.main()
