"""Scenario presets, seeded simulation runner, and economic reporting."""

from __future__ import annotations

import random
from dataclasses import asdict, dataclass, field
from typing import Callable, Optional

from .agents import (
    AgentAction,
    BaseAgent,
    PassiveStaker,
    RewardTimingAttacker,
    Whale,
    YieldChaser,
)
from .constants import LEDGERS_PER_DAY, STROOPS_PER_TOKEN
from .vault import VaultSimulator, VaultSnapshot

SCENARIO_NAMES = (
    "healthy-baseline",
    "mercenary-runway-drain",
    "jit-attacker-zero-fee",
)


@dataclass
class SimulationConfig:
    """Full parameter specification for a seeded economic simulation."""

    scenario_name: str = "healthy-baseline"
    seed: int = 42
    steps: int = 30
    ledgers_per_step: int = LEDGERS_PER_DAY * 3  # 3 days per step -> 90 days default
    initial_rate_bps: int = 800
    initial_reward_pool: int = 120_000 * STROOPS_PER_TOKEN
    deposit_fee_bps: int = 0
    unstake_fee_bps: int = 100
    claim_fee_bps: int = 0
    passive_count: int = 6
    passive_capital: int = 50_000 * STROOPS_PER_TOKEN
    chaser_count: int = 4
    chaser_capital: int = 75_000 * STROOPS_PER_TOKEN
    chaser_entry_apr_bps: int = 750
    chaser_exit_apr_bps: int = 500
    whale_count: int = 1
    whale_capital: int = 300_000 * STROOPS_PER_TOKEN
    whale_exit_step: int = 15
    attacker_count: int = 2
    attacker_capital: int = 150_000 * STROOPS_PER_TOKEN
    yield_events: dict[int, int] = field(default_factory=dict)
    rate_events: dict[int, int] = field(default_factory=dict)


@dataclass
class SharePricePathStats:
    start: float
    min: float
    max: float
    end: float
    series: list[float]


@dataclass
class ConcentrationReport:
    initial_top1: float
    peak_top1: float
    final_top1: float
    peak_top3: float
    final_top3: float
    peak_hhi: float
    final_hhi: float
    peak_gini: float
    final_gini: float


@dataclass
class RunwayReport:
    initial_projected_days: Optional[float]
    final_projected_days: Optional[float]
    initial_reward_pool: int
    final_reward_pool: int
    total_rewards_paid: int
    exhaustion_step: Optional[int]
    exhaustion_ledger: Optional[int]
    shortfall_events: int


@dataclass
class AttackerPnlReport:
    attacker_count: int
    total_attacker_deposited: int
    total_attacker_returned: int
    net_attacker_pnl: int
    net_attacker_pnl_tokens: float
    return_on_deployed_pct: float
    profitable_attack: bool


@dataclass
class SimulationReport:
    scenario_name: str
    seed: int
    steps: int
    ledgers_simulated: int
    total_actions: int
    total_fees_retained: int
    runway: RunwayReport
    share_price: SharePricePathStats
    concentration: ConcentrationReport
    attacker_pnl: AttackerPnlReport
    snapshots: list[VaultSnapshot]
    findings: list[str]

    def to_dict(self) -> dict:
        return asdict(self)


def build_scenario_config(name: str, seed: int = 42) -> SimulationConfig:
    """Return one of the three documented benchmark scenarios."""
    if name == "healthy-baseline":
        return SimulationConfig(
            scenario_name="healthy-baseline",
            seed=seed,
            steps=30,
            ledgers_per_step=LEDGERS_PER_DAY * 3,  # 90-day horizon
            initial_rate_bps=800,  # 8% APR
            initial_reward_pool=150_000 * STROOPS_PER_TOKEN,
            deposit_fee_bps=0,
            unstake_fee_bps=100,  # 1% exit fee deters JIT timing
            claim_fee_bps=0,
            passive_count=6,
            passive_capital=60_000 * STROOPS_PER_TOKEN,
            chaser_count=3,
            chaser_capital=50_000 * STROOPS_PER_TOKEN,
            chaser_entry_apr_bps=700,
            chaser_exit_apr_bps=500,
            whale_count=1,
            whale_capital=180_000 * STROOPS_PER_TOKEN,
            whale_exit_step=18,
            attacker_count=2,
            attacker_capital=120_000 * STROOPS_PER_TOKEN,
            yield_events={10: 15_000 * STROOPS_PER_TOKEN, 20: 15_000 * STROOPS_PER_TOKEN},
            rate_events={},
        )
    if name == "mercenary-runway-drain":
        return SimulationConfig(
            scenario_name="mercenary-runway-drain",
            seed=seed,
            steps=30,
            ledgers_per_step=LEDGERS_PER_DAY * 3,  # 90-day horizon
            initial_rate_bps=3_500,  # Unsustainable 35% APR
            initial_reward_pool=12_000 * STROOPS_PER_TOKEN,  # Underfunded pool
            deposit_fee_bps=0,
            unstake_fee_bps=50,
            claim_fee_bps=0,
            passive_count=4,
            passive_capital=40_000 * STROOPS_PER_TOKEN,
            chaser_count=6,
            chaser_capital=100_000 * STROOPS_PER_TOKEN,
            chaser_entry_apr_bps=1_200,
            chaser_exit_apr_bps=800,
            whale_count=1,
            whale_capital=400_000 * STROOPS_PER_TOKEN,
            whale_exit_step=12,
            attacker_count=2,
            attacker_capital=150_000 * STROOPS_PER_TOKEN,
            yield_events={},
            rate_events={},
        )
    if name == "jit-attacker-zero-fee":
        return SimulationConfig(
            scenario_name="jit-attacker-zero-fee",
            seed=seed,
            steps=30,
            ledgers_per_step=LEDGERS_PER_DAY * 2,  # 60-day horizon
            initial_rate_bps=1_000,  # 10% APR
            initial_reward_pool=100_000 * STROOPS_PER_TOKEN,
            deposit_fee_bps=0,
            unstake_fee_bps=0,  # Zero exit fee allows risk-free JIT extraction
            claim_fee_bps=0,
            passive_count=5,
            passive_capital=40_000 * STROOPS_PER_TOKEN,
            chaser_count=2,
            chaser_capital=40_000 * STROOPS_PER_TOKEN,
            chaser_entry_apr_bps=900,
            chaser_exit_apr_bps=600,
            whale_count=1,
            whale_capital=120_000 * STROOPS_PER_TOKEN,
            whale_exit_step=20,
            attacker_count=3,
            attacker_capital=250_000 * STROOPS_PER_TOKEN,
            yield_events={
                5: 25_000 * STROOPS_PER_TOKEN,
                12: 25_000 * STROOPS_PER_TOKEN,
                22: 25_000 * STROOPS_PER_TOKEN,
            },
            rate_events={},
        )
    raise ValueError(
        f"Unknown scenario {name!r}. Choose one of: {', '.join(SCENARIO_NAMES)}"
    )


def _build_agents(cfg: SimulationConfig, rng: random.Random) -> list[BaseAgent]:
    agents: list[BaseAgent] = []
    for i in range(cfg.passive_count):
        jitter = rng.uniform(0.85, 1.15)
        agents.append(
            PassiveStaker(
                agent_id=f"passive-{i + 1}",
                initial_capital=int(cfg.passive_capital * jitter),
                entry_step=rng.randint(0, 2),
                claim_interval_steps=rng.randint(8, 15),
            )
        )
    for i in range(cfg.chaser_count):
        jitter = rng.uniform(0.85, 1.15)
        agents.append(
            YieldChaser(
                agent_id=f"chaser-{i + 1}",
                initial_capital=int(cfg.chaser_capital * jitter),
                entry_apr_bps=cfg.chaser_entry_apr_bps + rng.randint(-100, 100),
                exit_apr_bps=cfg.chaser_exit_apr_bps + rng.randint(-50, 50),
                min_runway_days=rng.uniform(15.0, 30.0),
            )
        )
    for i in range(cfg.whale_count):
        agents.append(
            Whale(
                agent_id=f"whale-{i + 1}",
                initial_capital=cfg.whale_capital,
                entry_step=1,
                exit_step=cfg.whale_exit_step + i * 2,
                exit_tranches=2,
            )
        )
    for i in range(cfg.attacker_count):
        agents.append(
            RewardTimingAttacker(
                agent_id=f"attacker-{i + 1}",
                initial_capital=cfg.attacker_capital,
                min_target_apr_bps=max(400, cfg.initial_rate_bps - 200),
                hold_steps=1,
            )
        )
    return agents


def run_simulation(
    config: SimulationConfig,
    agent_factory: Optional[Callable[[SimulationConfig, random.Random], list[BaseAgent]]] = None,
) -> SimulationReport:
    """Execute a seeded agent-based vault simulation and return the full report."""
    rng = random.Random(config.seed)
    vault = VaultSimulator(
        reward_rate_bps=config.initial_rate_bps,
        reward_pool_balance=config.initial_reward_pool,
        deposit_fee_bps=config.deposit_fee_bps,
        unstake_fee_bps=config.unstake_fee_bps,
        claim_fee_bps=config.claim_fee_bps,
    )
    agents = (agent_factory or _build_agents)(config, rng)

    snapshots: list[VaultSnapshot] = []
    all_actions: list[AgentAction] = []
    exhaustion_step: Optional[int] = None
    exhaustion_ledger: Optional[int] = None
    initial_projected_days: Optional[float] = None

    for step_idx in range(config.steps):
        if step_idx in config.rate_events:
            vault.set_reward_rate_bps(config.rate_events[step_idx])

        # Yield happens at the end of a step after agents act (so JIT attackers
        # front-run yield events that happen in the current step).
        yield_amount = config.yield_events.get(step_idx, 0)
        upcoming_yield = yield_amount > 0

        turn_order = list(agents)
        rng.shuffle(turn_order)
        for agent in turn_order:
            actions = agent.step(
                vault=vault,
                step_index=step_idx,
                total_steps=config.steps,
                rng=rng,
                upcoming_yield=upcoming_yield,
            )
            all_actions.extend(actions)

        if step_idx == 0:
            runway_0 = vault.projected_runway_ledgers()
            initial_projected_days = (runway_0 / LEDGERS_PER_DAY) if runway_0 is not None else None

        if yield_amount > 0:
            vault.add_yield(yield_amount)

        vault.advance_ledgers(config.ledgers_per_step)
        snap = vault.snapshot()
        snapshots.append(snap)

        if exhaustion_step is None and vault.reward_pool_balance <= 0:
            exhaustion_step = step_idx
            exhaustion_ledger = vault.current_ledger

    # Settle remaining pending rewards at end of horizon to measure true attacker PnL
    # and pool exhaustion cleanly.
    for agent in agents:
        if isinstance(agent, RewardTimingAttacker):
            all_actions.extend(agent._do_claim(vault))
            all_actions.extend(agent._do_withdraw_all(vault))

    final_snap = vault.snapshot()
    if exhaustion_step is None and vault.reward_pool_balance <= 0:
        exhaustion_step = config.steps - 1
        exhaustion_ledger = vault.current_ledger

    prices = [s.share_price for s in snapshots] or [1.0]
    share_price_stats = SharePricePathStats(
        start=prices[0],
        min=min(prices),
        max=max(prices),
        end=final_snap.share_price,
        series=prices,
    )

    non_empty = [s for s in snapshots if s.active_stakers > 0] or snapshots
    concentration = ConcentrationReport(
        initial_top1=non_empty[0].top1_concentration,
        peak_top1=max(s.top1_concentration for s in non_empty),
        final_top1=final_snap.top1_concentration,
        peak_top3=max(s.top3_concentration for s in non_empty),
        final_top3=final_snap.top3_concentration,
        peak_hhi=max(s.hhi for s in non_empty),
        final_hhi=final_snap.hhi,
        peak_gini=max(s.gini for s in non_empty),
        final_gini=final_snap.gini,
    )

    runway = RunwayReport(
        initial_projected_days=initial_projected_days,
        final_projected_days=final_snap.projected_runway_days,
        initial_reward_pool=config.initial_reward_pool,
        final_reward_pool=vault.reward_pool_balance,
        total_rewards_paid=vault.total_rewards_paid,
        exhaustion_step=exhaustion_step,
        exhaustion_ledger=exhaustion_ledger,
        shortfall_events=vault.reward_shortfall_events,
    )

    attackers = [a for a in agents if a.role == "attacker"]
    dep = sum(a.total_deposited for a in attackers)
    ret = sum(a.total_withdrawn + a.total_claimed for a in attackers)
    net_pnl = sum(a.mark_to_market_pnl(vault) for a in attackers)
    roi_pct = (net_pnl / dep * 100.0) if dep > 0 else 0.0
    attacker_report = AttackerPnlReport(
        attacker_count=len(attackers),
        total_attacker_deposited=dep,
        total_attacker_returned=ret,
        net_attacker_pnl=net_pnl,
        net_attacker_pnl_tokens=net_pnl / STROOPS_PER_TOKEN,
        return_on_deployed_pct=roi_pct,
        profitable_attack=net_pnl > 0,
    )

    findings: list[str] = []
    if runway.exhaustion_step is not None or runway.shortfall_events > 0:
        findings.append(
            f"UNSTABLE RUNWAY: reward pool exhausted at step {runway.exhaustion_step} "
            f"(shortfall_events={runway.shortfall_events})."
        )
    if concentration.peak_top1 >= 0.5:
        findings.append(
            f"HIGH CONCENTRATION: peak single-staker share reached {concentration.peak_top1:.1%} "
            f"(HHI={concentration.peak_hhi:.3f})."
        )
    if attacker_report.profitable_attack:
        findings.append(
            f"EXPLOITABLE TIMING: attackers extracted +{attacker_report.net_attacker_pnl_tokens:,.2f} tokens "
            f"({attacker_report.return_on_deployed_pct:.2f}% ROI on deployed capital)."
        )
    if not findings:
        findings.append(
            "STABLE: reward pool remained solvent, attacker timing yielded net loss/neutral PnL, "
            "and share price progressed cleanly."
        )

    return SimulationReport(
        scenario_name=config.scenario_name,
        seed=config.seed,
        steps=config.steps,
        ledgers_simulated=vault.current_ledger,
        total_actions=len(all_actions),
        total_fees_retained=vault.total_fees_retained,
        runway=runway,
        share_price=share_price_stats,
        concentration=concentration,
        attacker_pnl=attacker_report,
        snapshots=snapshots,
        findings=findings,
    )
