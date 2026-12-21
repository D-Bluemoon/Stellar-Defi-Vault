"""CLI entrypoint for running seeded economic simulations."""

from __future__ import annotations

import argparse
import json
from typing import Sequence

from .constants import STROOPS_PER_TOKEN
from .scenarios import (
    SCENARIO_NAMES,
    SimulationConfig,
    SimulationReport,
    build_scenario_config,
    run_simulation,
)


def format_report_text(report: SimulationReport) -> str:
    """Render a concise human-readable simulation report."""
    init_runway = (
        f"{report.runway.initial_projected_days:.1f}d"
        if report.runway.initial_projected_days is not None
        else "inf"
    )
    final_runway = (
        f"{report.runway.final_projected_days:.1f}d"
        if report.runway.final_projected_days is not None
        else "inf"
    )
    exhausted = (
        f"step {report.runway.exhaustion_step} (ledger {report.runway.exhaustion_ledger})"
        if report.runway.exhaustion_step is not None
        else "never"
    )

    lines = [
        f"=== Scenario: {report.scenario_name} (seed={report.seed}, steps={report.steps}, ledgers={report.ledgers_simulated:,}) ===",
        "",
        "Reward Pool Runway:",
        f"  Initial projected runway : {init_runway}",
        f"  Final projected runway   : {final_runway}",
        f"  Reward pool (start->end) : {report.runway.initial_reward_pool / STROOPS_PER_TOKEN:,.2f} -> {report.runway.final_reward_pool / STROOPS_PER_TOKEN:,.2f} tokens",
        f"  Total rewards paid       : {report.runway.total_rewards_paid / STROOPS_PER_TOKEN:,.2f} tokens",
        f"  Exhausted at             : {exhausted} (shortfall events: {report.runway.shortfall_events})",
        "",
        "Share Price Path:",
        f"  Start / Min / Max / End  : {report.share_price.start:.6f} / {report.share_price.min:.6f} / {report.share_price.max:.6f} / {report.share_price.end:.6f}",
        f"  Fees retained in vault   : {report.total_fees_retained / STROOPS_PER_TOKEN:,.2f} tokens",
        "",
        "Concentration:",
        f"  Top-1 share (init/peak/end) : {report.concentration.initial_top1:.1%} / {report.concentration.peak_top1:.1%} / {report.concentration.final_top1:.1%}",
        f"  Top-3 share (peak/end)      : {report.concentration.peak_top3:.1%} / {report.concentration.final_top3:.1%}",
        f"  HHI (peak/end)              : {report.concentration.peak_hhi:.4f} / {report.concentration.final_hhi:.4f}",
        f"  Gini (peak/end)             : {report.concentration.peak_gini:.4f} / {report.concentration.final_gini:.4f}",
        "",
        "Attacker PnL:",
        f"  Attackers / Actions      : {report.attacker_pnl.attacker_count} agents / {report.total_actions} total vault actions",
        f"  Capital deployed         : {report.attacker_pnl.total_attacker_deposited / STROOPS_PER_TOKEN:,.2f} tokens",
        f"  Total returned           : {report.attacker_pnl.total_attacker_returned / STROOPS_PER_TOKEN:,.2f} tokens",
        f"  Net attacker PnL         : {report.attacker_pnl.net_attacker_pnl_tokens:+,.2f} tokens ({report.attacker_pnl.return_on_deployed_pct:+.2f}% ROI)",
        "",
        "Findings:",
        *[f"  - {finding}" for finding in report.findings],
    ]
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="python3 -m sim",
        description="Agent-based economic simulation harness for Stellar DeFi Vault.",
    )
    parser.add_argument(
        "--scenario",
        choices=SCENARIO_NAMES,
        default="healthy-baseline",
        help="Named preset scenario to run (default: healthy-baseline).",
    )
    parser.add_argument(
        "--all-scenarios",
        action="store_true",
        help="Run all three built-in scenarios.",
    )
    parser.add_argument("--seed", type=int, default=42, help="PRNG seed for reproducibility.")
    parser.add_argument("--steps", type=int, default=None, help="Override simulation steps.")
    parser.add_argument("--rate-bps", type=int, default=None, help="Override reward rate in bps.")
    parser.add_argument(
        "--unstake-fee-bps",
        type=int,
        default=None,
        help="Override unstake fee in bps (0..500).",
    )
    parser.add_argument(
        "--reward-pool",
        type=float,
        default=None,
        help="Override initial reward pool in whole tokens.",
    )
    parser.add_argument("--json", action="store_true", help="Emit machine-readable JSON output.")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    names = list(SCENARIO_NAMES) if args.all_scenarios else [args.scenario]
    reports: list[SimulationReport] = []
    for name in names:
        cfg: SimulationConfig = build_scenario_config(name, seed=args.seed)
        if args.steps is not None:
            cfg.steps = args.steps
        if args.rate_bps is not None:
            cfg.initial_rate_bps = args.rate_bps
        if args.unstake_fee_bps is not None:
            cfg.unstake_fee_bps = args.unstake_fee_bps
        if args.reward_pool is not None:
            cfg.initial_reward_pool = int(args.reward_pool * STROOPS_PER_TOKEN)
        reports.append(run_simulation(cfg))

    if args.json:
        payload = [r.to_dict() for r in reports] if args.all_scenarios else reports[0].to_dict()
        print(json.dumps(payload, indent=2))
    else:
        print("\n\n".join(format_report_text(r) for r in reports))
    return 0
