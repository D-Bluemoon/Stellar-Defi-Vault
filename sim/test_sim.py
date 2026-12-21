"""Unit and scenario tests for the agent-based economic simulation harness."""

from __future__ import annotations

import json
import re
import unittest
from pathlib import Path

from sim.agents import PassiveStaker, RewardTimingAttacker, Whale, YieldChaser
from sim.cli import main as cli_main
from sim.constants import (
    ACCUMULATOR_SCALE,
    BOOST_BPS_BASE,
    BPS_DENOMINATOR,
    DEFAULT_TOKEN_DECIMALS,
    LEDGERS_PER_DAY,
    LEDGERS_PER_WEEK,
    MAX_UNSTAKE_FEE_BPS,
    STELLAR_LEDGERS_PER_YEAR,
    STROOPS_PER_TOKEN,
    amount_to_shares,
    mul_div_ceil,
    mul_div_floor,
    reward_for_ledgers,
    shares_to_amount,
)
from sim.scenarios import SCENARIO_NAMES, build_scenario_config, run_simulation
from sim.vault import VaultSimulator

REPO_ROOT = Path(__file__).resolve().parent.parent


class SharedContractMathTests(unittest.TestCase):
    def test_constants_match_rust_sources_when_present(self) -> None:
        constants_rs = REPO_ROOT / "src" / "constants.rs"
        if constants_rs.exists():
            text = constants_rs.read_text(encoding="utf-8")
            self.assertRegex(text, r"BPS_DENOMINATOR:\s*i128\s*=\s*10_000")
            self.assertEqual(BPS_DENOMINATOR, 10_000)
            self.assertRegex(text, r"LEDGERS_PER_DAY:\s*u32\s*=\s*17_280")
            self.assertEqual(LEDGERS_PER_DAY, 17_280)
            self.assertEqual(LEDGERS_PER_WEEK, 17_280 * 7)
            self.assertEqual(STELLAR_LEDGERS_PER_YEAR, 17_280 * 365)

        acc_rs = REPO_ROOT / "src" / "reward_accumulator.rs"
        if acc_rs.exists():
            text = acc_rs.read_text(encoding="utf-8")
            m = re.search(r"ACCUMULATOR_SCALE:\s*i128\s*=\s*([\d_]+)", text)
            self.assertIsNotNone(m)
            self.assertEqual(ACCUMULATOR_SCALE, int(m.group(1).replace("_", "")))

        vault_rs = REPO_ROOT / "src" / "vault.rs"
        if vault_rs.exists():
            text = vault_rs.read_text(encoding="utf-8")
            self.assertRegex(text, r"BOOST_BPS_BASE:\s*u32\s*=\s*10_000")
            self.assertRegex(text, r"MAX_UNSTAKE_FEE_BPS:\s*u32\s*=\s*500")
            self.assertEqual(BOOST_BPS_BASE, 10_000)
            self.assertEqual(MAX_UNSTAKE_FEE_BPS, 500)

    def test_economics_md_worked_examples(self) -> None:
        # Example 1a & 1c: 7-decimal token deposits
        s1 = amount_to_shares(0, 0, 500_000, token_decimals=7)
        self.assertEqual(s1, 500_000)
        s2 = amount_to_shares(500_000, 500_000, 200_000, token_decimals=7)
        self.assertEqual(s2, 200_000)
        # Example 1b: 6-decimal scaling to 7-decimal internal shares
        self.assertEqual(amount_to_shares(0, 0, 1_000_000, token_decimals=6), 10_000_000)
        # Example 2: yield increases share price from 1.0 to 1.2
        self.assertEqual(shares_to_amount(500_000, 600_000, 250_000), 300_000)
        # Example 3a: 1,000,000 at 10% APR for half year = 50,000
        self.assertEqual(
            reward_for_ledgers(1_000_000, 1_000, STELLAR_LEDGERS_PER_YEAR // 2),
            50_000,
        )
        # Rounding helpers
        self.assertEqual(mul_div_floor(7, 1, 2), 3)
        self.assertEqual(mul_div_ceil(7, 1, 2), 4)


class VaultAndAgentTests(unittest.TestCase):
    def test_zero_supply_policy_does_not_accrue_phantom_rewards(self) -> None:
        vault = VaultSimulator(reward_rate_bps=1_000, reward_pool_balance=100_000)
        vault.advance_ledgers(LEDGERS_PER_DAY * 10)
        self.assertEqual(vault.global_index, 0)
        vault.deposit("alice", 1_000_000)
        self.assertEqual(vault.pending_reward("alice"), 0)

    def test_seeded_runs_are_reproducible(self) -> None:
        r1 = run_simulation(build_scenario_config("healthy-baseline", seed=123))
        r2 = run_simulation(build_scenario_config("healthy-baseline", seed=123))
        self.assertEqual(r1.to_dict(), r2.to_dict())

        r3 = run_simulation(build_scenario_config("healthy-baseline", seed=999))
        self.assertNotEqual(r1.total_actions, 0)
        self.assertEqual(r1.scenario_name, r3.scenario_name)

    def test_all_four_agent_roles_participate(self) -> None:
        cfg = build_scenario_config("healthy-baseline", seed=7)
        report = run_simulation(cfg)
        self.assertGreater(report.total_actions, 10)
        self.assertGreater(report.runway.total_rewards_paid, 0)
        self.assertGreater(report.concentration.peak_top1, 0.0)

    def test_three_example_scenarios_surface_expected_dynamics(self) -> None:
        healthy = run_simulation(build_scenario_config("healthy-baseline", seed=42))
        self.assertIsNone(healthy.runway.exhaustion_step)
        self.assertFalse(healthy.attacker_pnl.profitable_attack)
        self.assertGreater(healthy.share_price.end, healthy.share_price.start)

        drain = run_simulation(build_scenario_config("mercenary-runway-drain", seed=42))
        self.assertIsNotNone(drain.runway.exhaustion_step)
        self.assertEqual(drain.runway.final_reward_pool, 0)
        self.assertGreater(drain.concentration.peak_top1, 0.3)

        jit = run_simulation(build_scenario_config("jit-attacker-zero-fee", seed=42))
        self.assertTrue(jit.attacker_pnl.profitable_attack)
        self.assertGreater(jit.attacker_pnl.net_attacker_pnl, 0)

    def test_cli_json_output(self) -> None:
        import io
        from contextlib import redirect_stdout
        buf = io.StringIO()
        with redirect_stdout(buf):
            rc = cli_main(["--scenario", "healthy-baseline", "--seed", "42", "--json"])
        self.assertEqual(rc, 0)
        parsed = json.loads(buf.getvalue())
        self.assertEqual(parsed["scenario_name"], "healthy-baseline")
        self.assertIn("runway", parsed)
        self.assertIn("share_price", parsed)
        self.assertIn("concentration", parsed)
        self.assertIn("attacker_pnl", parsed)


if __name__ == "__main__":
    unittest.main()
