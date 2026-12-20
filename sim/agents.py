"""Agent archetypes for economic and adversarial stress testing."""

from __future__ import annotations

import random
from dataclasses import dataclass, field
from typing import Literal

from .constants import LEDGERS_PER_DAY
from .vault import VaultSimulator

ActionKind = Literal["deposit", "withdraw", "claim"]


@dataclass
class AgentAction:
    """Single action executed by an agent during a simulation step."""

    agent_id: str
    role: str
    ledger: int
    kind: ActionKind
    amount_or_shares: int
    tokens_in: int = 0
    tokens_out: int = 0


@dataclass
class BaseAgent:
    """Base depositor/adversary tracking cashflows and PnL."""

    agent_id: str
    role: str
    initial_capital: int
    cash: int = field(init=False)
    total_deposited: int = 0
    total_withdrawn: int = 0
    total_claimed: int = 0

    def __post_init__(self) -> None:
        self.cash = self.initial_capital

    def step(
        self,
        vault: VaultSimulator,
        step_index: int,
        total_steps: int,
        rng: random.Random,
        upcoming_yield: bool = False,
    ) -> list[AgentAction]:
        raise NotImplementedError

    def mark_to_market_pnl(self, vault: VaultSimulator) -> int:
        """Net profit/loss in base units including current redeemable value & pending rewards."""
        position_val = vault.position_value(self.agent_id)
        claimable = min(vault.pending_reward(self.agent_id), vault.reward_pool_balance)
        return (self.total_withdrawn + self.total_claimed + position_val + claimable) - self.total_deposited

    def realized_pnl(self) -> int:
        """Cash-settled profit/loss in base units (withdrawn + claimed - deposited)."""
        return (self.total_withdrawn + self.total_claimed) - self.total_deposited

    def _do_deposit(self, vault: VaultSimulator, amount: int) -> list[AgentAction]:
        spend = min(amount, self.cash)
        if spend <= 0:
            return []
        shares = vault.deposit(self.agent_id, spend)
        if shares <= 0:
            return []
        self.cash -= spend
        self.total_deposited += spend
        return [
            AgentAction(
                agent_id=self.agent_id,
                role=self.role,
                ledger=vault.current_ledger,
                kind="deposit",
                amount_or_shares=shares,
                tokens_in=spend,
            )
        ]

    def _do_withdraw_all(self, vault: VaultSimulator) -> list[AgentAction]:
        shares = vault.user_shares.get(self.agent_id, 0)
        if shares <= 0:
            return []
        net = vault.withdraw(self.agent_id, shares)
        self.cash += net
        self.total_withdrawn += net
        return [
            AgentAction(
                agent_id=self.agent_id,
                role=self.role,
                ledger=vault.current_ledger,
                kind="withdraw",
                amount_or_shares=shares,
                tokens_out=net,
            )
        ]

    def _do_withdraw_fraction(self, vault: VaultSimulator, fraction: float) -> list[AgentAction]:
        shares = vault.user_shares.get(self.agent_id, 0)
        burn = int(shares * fraction)
        if burn <= 0:
            return []
        net = vault.withdraw(self.agent_id, burn)
        self.cash += net
        self.total_withdrawn += net
        return [
            AgentAction(
                agent_id=self.agent_id,
                role=self.role,
                ledger=vault.current_ledger,
                kind="withdraw",
                amount_or_shares=burn,
                tokens_out=net,
            )
        ]

    def _do_claim(self, vault: VaultSimulator) -> list[AgentAction]:
        net = vault.claim(self.agent_id)
        if net <= 0:
            return []
        self.cash += net
        self.total_claimed += net
        return [
            AgentAction(
                agent_id=self.agent_id,
                role=self.role,
                ledger=vault.current_ledger,
                kind="claim",
                amount_or_shares=net,
                tokens_out=net,
            )
        ]


@dataclass
class PassiveStaker(BaseAgent):
    """Long-term staker who enters early, holds steadily, and rarely claims."""

    entry_step: int = 0
    claim_interval_steps: int = 12
    deposit_fraction: float = 0.85

    def __init__(
        self,
        agent_id: str,
        initial_capital: int,
        entry_step: int = 0,
        claim_interval_steps: int = 12,
        deposit_fraction: float = 0.85,
    ) -> None:
        super().__init__(agent_id=agent_id, role="passive_staker", initial_capital=initial_capital)
        self.entry_step = entry_step
        self.claim_interval_steps = claim_interval_steps
        self.deposit_fraction = deposit_fraction

    def step(
        self,
        vault: VaultSimulator,
        step_index: int,
        total_steps: int,
        rng: random.Random,
        upcoming_yield: bool = False,
    ) -> list[AgentAction]:
        actions: list[AgentAction] = []
        held = vault.user_shares.get(self.agent_id, 0)
        if held == 0 and step_index >= self.entry_step and self.cash > 0:
            amount = int(self.initial_capital * self.deposit_fraction)
            actions.extend(self._do_deposit(vault, amount))
        elif held > 0 and self.claim_interval_steps > 0 and step_index > 0 and step_index % self.claim_interval_steps == 0:
            if rng.random() < 0.75:
                actions.extend(self._do_claim(vault))
        return actions


@dataclass
class YieldChaser(BaseAgent):
    """Mercenary depositor entering when APR/runway is attractive and fleeing on compression."""

    entry_apr_bps: int = 900
    exit_apr_bps: int = 600
    min_runway_days: float = 20.0
    claim_on_exit: bool = True

    def __init__(
        self,
        agent_id: str,
        initial_capital: int,
        entry_apr_bps: int = 900,
        exit_apr_bps: int = 600,
        min_runway_days: float = 20.0,
    ) -> None:
        super().__init__(agent_id=agent_id, role="yield_chaser", initial_capital=initial_capital)
        self.entry_apr_bps = entry_apr_bps
        self.exit_apr_bps = exit_apr_bps
        self.min_runway_days = min_runway_days

    def step(
        self,
        vault: VaultSimulator,
        step_index: int,
        total_steps: int,
        rng: random.Random,
        upcoming_yield: bool = False,
    ) -> list[AgentAction]:
        actions: list[AgentAction] = []
        apr = vault.effective_apr_bps()
        runway_ledgers = vault.projected_runway_ledgers()
        runway_days = float("inf") if runway_ledgers is None else runway_ledgers / LEDGERS_PER_DAY
        held = vault.user_shares.get(self.agent_id, 0)

        if held == 0:
            if apr >= self.entry_apr_bps and runway_days >= self.min_runway_days and rng.random() < 0.8:
                actions.extend(self._do_deposit(vault, self.cash))
        else:
            should_exit = apr < self.exit_apr_bps or runway_days < self.min_runway_days
            if should_exit and rng.random() < 0.85:
                if self.claim_on_exit:
                    actions.extend(self._do_claim(vault))
                actions.extend(self._do_withdraw_all(vault))
            elif step_index % 4 == 0 and vault.pending_reward(self.agent_id) > 0:
                actions.extend(self._do_claim(vault))
        return actions


@dataclass
class Whale(BaseAgent):
    """Large concentrated depositor executing staged or panic exits."""

    entry_step: int = 1
    exit_step: int = 15
    exit_tranches: int = 2
    panic_runway_days: float = 10.0
    exited_tranches: int = 0

    def __init__(
        self,
        agent_id: str,
        initial_capital: int,
        entry_step: int = 1,
        exit_step: int = 15,
        exit_tranches: int = 2,
        panic_runway_days: float = 10.0,
    ) -> None:
        super().__init__(agent_id=agent_id, role="whale", initial_capital=initial_capital)
        self.entry_step = entry_step
        self.exit_step = exit_step
        self.exit_tranches = max(1, exit_tranches)
        self.panic_runway_days = panic_runway_days

    def step(
        self,
        vault: VaultSimulator,
        step_index: int,
        total_steps: int,
        rng: random.Random,
        upcoming_yield: bool = False,
    ) -> list[AgentAction]:
        actions: list[AgentAction] = []
        held = vault.user_shares.get(self.agent_id, 0)
        runway_ledgers = vault.projected_runway_ledgers()
        runway_days = float("inf") if runway_ledgers is None else runway_ledgers / LEDGERS_PER_DAY

        if held == 0 and self.exited_tranches == 0 and step_index >= self.entry_step:
            actions.extend(self._do_deposit(vault, self.cash))
            return actions

        if held > 0:
            panic = runway_days < self.panic_runway_days
            if panic:
                actions.extend(self._do_claim(vault))
                actions.extend(self._do_withdraw_all(vault))
                self.exited_tranches = self.exit_tranches
            elif step_index >= self.exit_step and self.exited_tranches < self.exit_tranches:
                actions.extend(self._do_claim(vault))
                remaining_tranches = self.exit_tranches - self.exited_tranches
                if remaining_tranches <= 1:
                    actions.extend(self._do_withdraw_all(vault))
                else:
                    actions.extend(self._do_withdraw_fraction(vault, 1.0 / remaining_tranches))
                self.exited_tranches += 1
        return actions


@dataclass
class RewardTimingAttacker(BaseAgent):
    """Adversary timing deposits around yield injections and reward peaks, then exiting."""

    min_target_apr_bps: int = 500
    hold_steps: int = 1
    entered_step: int = -1

    def __init__(
        self,
        agent_id: str,
        initial_capital: int,
        min_target_apr_bps: int = 500,
        hold_steps: int = 1,
    ) -> None:
        super().__init__(agent_id=agent_id, role="attacker", initial_capital=initial_capital)
        self.min_target_apr_bps = min_target_apr_bps
        self.hold_steps = max(1, hold_steps)

    def step(
        self,
        vault: VaultSimulator,
        step_index: int,
        total_steps: int,
        rng: random.Random,
        upcoming_yield: bool = False,
    ) -> list[AgentAction]:
        actions: list[AgentAction] = []
        held = vault.user_shares.get(self.agent_id, 0)

        # If currently holding, exit after `hold_steps` (claim rewards + burn shares)
        if held > 0:
            if step_index - self.entered_step >= self.hold_steps or step_index == total_steps - 1:
                actions.extend(self._do_claim(vault))
                actions.extend(self._do_withdraw_all(vault))
                self.entered_step = -1
            return actions

        # Enter right before an anticipated yield injection or high-APR reward window
        high_apr = vault.effective_apr_bps() >= self.min_target_apr_bps and vault.reward_pool_balance > 0
        near_end = step_index >= total_steps - 1
        if not near_end and self.cash > 0 and (upcoming_yield or (high_apr and rng.random() < 0.65)):
            acted = self._do_deposit(vault, self.cash)
            if acted:
                self.entered_step = step_index
                actions.extend(acted)
        return actions
