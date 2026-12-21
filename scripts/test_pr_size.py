"""Unit tests for PR size labeling, ignore filters, and second-reviewer logic."""

import unittest

from pr_size import (
    CONTRACT_SECOND_REVIEWER_THRESHOLD,
    analyze_pr_files,
    build_warning_comment,
    classify_size,
    count_approvals,
    is_contract_logic_file,
    is_ignored_file,
)


class PrSizeTests(unittest.TestCase):
    def test_size_thresholds(self):
        self.assertEqual(classify_size(0), "size/xs")
        self.assertEqual(classify_size(9), "size/xs")
        self.assertEqual(classify_size(10), "size/s")
        self.assertEqual(classify_size(49), "size/s")
        self.assertEqual(classify_size(50), "size/m")
        self.assertEqual(classify_size(249), "size/m")
        self.assertEqual(classify_size(250), "size/l")
        self.assertEqual(classify_size(499), "size/l")
        self.assertEqual(classify_size(500), "size/xl")
        self.assertEqual(classify_size(2000), "size/xl")

    def test_ignores_lockfiles_and_generated_files(self):
        ignored = [
            "Cargo.lock",
            "package-lock.json",
            "packages/sdk/package-lock.json",
            "examples/frontend/package-lock.json",
            "yarn.lock",
            "pnpm-lock.yaml",
            "interface-spec/VaultContract.json",
            "src/snapshots/stellar_defi_vault__test_event_snapshots__deposit.snap",
            "test_snapshots/foo.json",
            "dist/bundle.min.js",
            "src/abi.generated.ts",
        ]
        for path in ignored:
            self.assertTrue(is_ignored_file(path), f"expected ignored: {path}")

        self.assertFalse(is_ignored_file("src/vault.rs"))
        self.assertFalse(is_ignored_file("README.md"))
        self.assertFalse(is_ignored_file("packages/sdk/src/index.ts"))

    def test_contract_logic_file_detection(self):
        self.assertTrue(is_contract_logic_file("src/vault.rs"))
        self.assertTrue(is_contract_logic_file("src/balance/rewards.rs"))
        self.assertTrue(is_contract_logic_file("contracts/linear-vesting/src/lib.rs"))
        self.assertTrue(is_contract_logic_file("features/nft_lending.rs"))

        self.assertFalse(is_contract_logic_file("src/test.rs"))
        self.assertFalse(is_contract_logic_file("src/test_exit.rs"))
        self.assertFalse(is_contract_logic_file("tests/regressions/issue_784_mul_div_overflow.rs"))
        self.assertFalse(is_contract_logic_file("fuzz/fuzz_targets/reward_calculation.rs"))
        self.assertFalse(is_contract_logic_file("docs/ECONOMICS.md"))

    def test_analyze_pr_files_excludes_ignored_and_triggers_flags(self):
        files = [
            {"filename": "Cargo.lock", "additions": 400, "deletions": 200},
            {"filename": "interface-spec/VaultContract.json", "additions": 300, "deletions": 0},
            {"filename": "src/vault.rs", "additions": 80, "deletions": 20},
            {"filename": "src/test_exit.rs", "additions": 450, "deletions": 0},
        ]
        report = analyze_pr_files(files)
        self.assertEqual(report.total_changed_lines, 550)
        self.assertEqual(report.contract_logic_lines, 100)
        self.assertEqual(report.size_label, "size/xl")
        self.assertTrue(report.needs_split_warning)
        self.assertTrue(report.needs_second_reviewer)
        self.assertEqual(len(report.ignored_files), 2)

        below = analyze_pr_files(
            [
                {"filename": "src/vault.rs", "additions": CONTRACT_SECOND_REVIEWER_THRESHOLD - 1, "deletions": 0},
                {"filename": "Cargo.lock", "additions": 900, "deletions": 0},
            ]
        )
        self.assertEqual(below.size_label, "size/m")
        self.assertFalse(below.needs_split_warning)
        self.assertFalse(below.needs_second_reviewer)

    def test_count_approvals_tracks_latest_non_author_reviews(self):
        reviews = [
            {"user": {"login": "author"}, "state": "APPROVED"},
            {"user": {"login": "alice"}, "state": "APPROVED"},
            {"user": {"login": "alice"}, "state": "CHANGES_REQUESTED"},
            {"user": {"login": "bob"}, "state": "COMMENTED"},
            {"user": {"login": "bob"}, "state": "APPROVED"},
            {"user": {"login": "carol"}, "state": "APPROVED"},
        ]
        self.assertEqual(count_approvals(reviews, "author"), 2)

    def test_warning_comment_includes_split_and_guidelines_link(self):
        report = analyze_pr_files(
            [
                {"filename": "src/vault.rs", "additions": 120, "deletions": 10},
                {"filename": "docs/ARCHITECTURE.md", "additions": 400, "deletions": 0},
            ]
        )
        body = build_warning_comment(report)
        self.assertIsNotNone(body)
        self.assertIn("size/xl", body)
        self.assertIn("CONTRIBUTING.md", body)
        self.assertIn("MAINTAINING.md", body)
        self.assertIn("needs-second-reviewer", body)
        self.assertIn("2 approving reviews", body)

        small_report = analyze_pr_files([{"filename": "README.md", "additions": 5, "deletions": 0}])
        self.assertIsNone(build_warning_comment(small_report))


if __name__ == "__main__":
    unittest.main()
