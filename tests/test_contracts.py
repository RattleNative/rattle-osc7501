"""Regression tests for the public postcondition check."""
from pathlib import Path
import tempfile
import unittest

import contracts


class Contracts(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.src = self.root / "lib.rt"

    def test_comments_literals_and_visibility(self):
        self.src.write_text('''
            /* outer /* pub fn nested() {} */ pub fn example() {} */
            pub(crate) fn helper() { let s = "pub fn string() {}"; }
            // pub fn docs() {}
            pub fn read() -> usize ensures { result ≡ 0 } { 0 }
        ''')
        self.assertEqual(contracts.check(self.root), 1)

    def test_named_and_multiline(self):
        self.src.write_text("""
            pub
            fn step(&mut self) -> usize
                requires { self.old.n > 0 }
                ensures state { self.new ≡ record self.old { n = 0 } }
                ensures value { result ≡ self.old.n }
            { 0 }
        """)
        self.assertEqual(contracts.check(self.root), 1)

    def test_cannot_borrow_another_contract(self):
        self.src.write_text("""
            pub fn missing() -> usize /* ensures { result ≡ 1 } */
                requires { true } { 1 }
            pub fn covered() -> usize ensures { result ≡ 1 } { 1 }
        """)
        with self.assertRaisesRegex(ValueError, "missing: missing ensures"):
            contracts.check(self.root)

    def test_partial_contracts(self):
        for post, missing in [("true", "result"), ("result ≡ 1", "self.new")]:
            with self.subTest(post=post):
                self.src.write_text("pub fn update(&mut self) -> usize ensures { " + post + " } { 1 }")
                with self.assertRaisesRegex(ValueError, "missing " + missing):
                    contracts.check(self.root)

    def test_empty_inventory_and_rust_module(self):
        with self.assertRaisesRegex(ValueError, "No public"):
            contracts.check(self.root)
        self.src.with_suffix(".rs").write_text("pub fn hidden() {}")
        with self.assertRaisesRegex(ValueError, "native"):
            contracts.check(self.root)


if __name__ == "__main__":
    unittest.main()
