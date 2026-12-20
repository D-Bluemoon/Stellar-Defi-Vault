"""Contract-faithful Soroban vault state machine for economic simulations."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Optional

from .constants import (
    ACCUMULATOR_SCALE,
    BOOST_BPS_BASE,
    BPS_DENOMINATOR,
    DEFAULT_TOKEN_DECIMALS,
    LEDGERS_PER_DAY,
    MAX_UNSTAKE_FEE_BPS,
    STELLAR_LEDGERS_PER_YEAR,
    amount_to_shares,
    gini_coefficient,
    hhi_concentration,
    mul_div_floor,
    shares_to_amount,
)


@dataclass
class VaultSnapshot:
    """Point-in-time economic snapshot of the simulated vault."""

    ledger: int
    total_deposited: int
    total_shares: int
    share_price: float
    reward_rate_bps: int
    reward_pool_balance: int
    projected_runway_ledgers: Optional[int]
    projected_runway_days: Optional[float]
    top1_concentration: float
    top3_concentration: float
    hhi: float
    gini: float
    active_stakers: int


@dataclass
class VaultSimulator:
    """In-memory deterministic model of Stellar-Defi-Vault accounting."""

    reward_rate_bps: int = 800
    reward_pool_balance: int = 0
    deposit_fee_bps: int = 0
    unstake_fee_bps: int = 0
    claim_fee_bps: int = 0
    token_decimals: int = DEFAULT_TOKEN_DECIMALS
    current_ledger: int = 0
    total_deposited: int = 0
    total_shares: int = 0
    global_index: int = 0
    last_accumulator_ledger: int = 0
    total_rewards_paid: int = 0
    reward_shortfall_events: int = 0
    total_fees_retained: int = 0
    user_shares: dict[str, int] = field(default_factory=dict)
    user_checkpoints: dict[str, int] = field(default_factory=dict)
    user_accrued: dict[str, int] = field(default_factory=dict)
    user_deposited_ledger: dict[str, int] = field(default_factory=dict)

    def __post_init__(self) -> None:
        if self.unstake_fee_bps < 0 or self.unstake_fee_bps > MAX_UNSTAKE_FEE_BPS:
            raise ValueError(
                f"unstake_fee_bps={self.unstake_fee_bps} outside [0, {MAX_UNSTAKE_FEE_BPS}]"
            )
        if self.deposit_fee_bps < 0 or self.deposit_fee_bps >= BPS_DENOMINATOR:
            raise ValueError(f"deposit_fee_bps={self.deposit_fee_bps} out of range")
        if self.claim_fee_bps < 0 or self.claim_fee_bps >= BPS_DENOMINATOR:
            raise ValueError(f"claim_fee_bps={self.claim_fee_bps} out of range")

    def share_price(self) -> float:
        """Current share price D / S (1.0 when empty)."""
        if self.total_shares == 0:
            return 1.0
        return self.total_deposited / self.total_shares

    def update_global_accumulator(self) -> int:
        """Advance the global reward-per-share index (src/reward_accumulator.rs)."""
        if self.current_ledger <= self.last_accumulator_ledger:
            return self.global_index
        elapsed = self.current_ledger - self.last_accumulator_ledger
        if self.total_shares > 0 and self.reward_rate_bps > 0 and elapsed > 0:
            numerator = self.reward_rate_bps * elapsed * ACCUMULATOR_SCALE
            denominator = BOOST_BPS_BASE * STELLAR_LEDGERS_PER_YEAR
            delta_index = numerator // denominator
            self.global_index += delta_index
        # Zero-supply policy (#1019): advance last_ledger even when total_shares == 0
        self.last_accumulator_ledger = self.current_ledger
        return self.global_index

    def _accrue_user(self, user: str) -> int:
        """Settle a user's pending accumulator delta into user_accrued."""
        self.update_global_accumulator()
        shares = self.user_shares.get(user, 0)
        if shares > 0:
            checkpoint = self.user_checkpoints.get(user, self.global_index)
            if self.global_index > checkpoint:
                delta = self.global_index - checkpoint
                earned = (shares * delta) // ACCUMULATOR_SCALE
                if earned > 0:
                    self.user_accrued[user] = self.user_accrued.get(user, 0) + earned
        self.user_checkpoints[user] = self.global_index
        return self.user_accrued.get(user, 0)

    def pending_reward(self, user: str) -> int:
        """Read-only pending reward for user at current_ledger."""
        shares = self.user_shares.get(user, 0)
        accrued = self.user_accrued.get(user, 0)
        if shares <= 0:
            return accrued
        simulated_index = self.global_index
        if self.current_ledger > self.last_accumulator_ledger and self.total_shares > 0 and self.reward_rate_bps > 0:
            elapsed = self.current_ledger - self.last_accumulator_ledger
            simulated_index += (self.reward_rate_bps * elapsed * ACCUMULATOR_SCALE) // (
                BOOST_BPS_BASE * STELLAR_LEDGERS_PER_YEAR
            )
        checkpoint = self.user_checkpoints.get(user, simulated_index)
        delta = max(0, simulated_index - checkpoint)
        return accrued + (shares * delta) // ACCUMULATOR_SCALE

    def advance_ledgers(self, ledgers: int) -> None:
        """Move ledger clock forward and update global accumulator."""
        if ledgers < 0:
            raise ValueError("cannot advance by negative ledgers")
        self.current_ledger += ledgers
        self.update_global_accumulator()

    def deposit(self, user: str, amount: int) -> int:
        """Deposit tokens into the vault and mint shares."""
        if amount <= 0:
            return 0
        self._accrue_user(user)
        fee = mul_div_floor(amount, self.deposit_fee_bps, BPS_DENOMINATOR)
        effective_amount = amount - fee
        if effective_amount <= 0:
            return 0
        shares = amount_to_shares(
            self.total_shares,
            self.total_deposited,
            effective_amount,
            self.token_decimals,
        )
        if shares <= 0:
            return 0
        self.total_fees_retained += fee
        self.total_deposited += amount
        self.total_shares += shares
        self.user_shares[user] = self.user_shares.get(user, 0) + shares
        if user not in self.user_deposited_ledger:
            self.user_deposited_ledger[user] = self.current_ledger
        return shares

    def withdraw(self, user: str, shares: int) -> int:
        """Burn shares and return net tokens after unstake fee."""
        held = self.user_shares.get(user, 0)
        shares = min(shares, held)
        if shares <= 0 or self.total_shares <= 0:
            return 0
        self._accrue_user(user)
        gross = shares_to_amount(self.total_shares, self.total_deposited, shares)
        fee = mul_div_floor(gross, self.unstake_fee_bps, BPS_DENOMINATOR)
        net = gross - fee
        self.user_shares[user] = held - shares
        self.total_shares -= shares
        # Fee stays in the vault backing remaining shares when pool remains non-empty;
        # if last share exits, gross leaves so total_deposited drains cleanly.
        if self.total_shares == 0:
            self.total_deposited = max(0, self.total_deposited - gross)
            self.total_fees_retained += fee
        else:
            self.total_deposited = max(0, self.total_deposited - net)
            self.total_fees_retained += fee
        if self.user_shares[user] == 0:
            self.user_deposited_ledger.pop(user, None)
        return net

    def claim(self, user: str) -> int:
        """Claim accrued rewards from the reward pool, bounded by pool solvency."""
        accrued = self._accrue_user(user)
        if accrued <= 0:
            return 0
        if self.reward_pool_balance <= 0:
            self.reward_shortfall_events += 1
            return 0
        payable = min(accrued, self.reward_pool_balance)
        if payable < accrued:
            self.reward_shortfall_events += 1
        fee = mul_div_floor(payable, self.claim_fee_bps, BPS_DENOMINATOR)
        net = payable - fee
        self.user_accrued[user] = accrued - payable
        self.reward_pool_balance -= payable
        self.total_rewards_paid += payable
        self.total_fees_retained += fee
        return net

    def add_yield(self, amount: int) -> None:
        """Admin injects yield without minting new shares, increasing share price."""
        if amount <= 0:
            return
        self.update_global_accumulator()
        self.total_deposited += amount

    def set_reward_rate_bps(self, new_rate_bps: int) -> None:
        """Update reward rate after settling the accumulator."""
        self.update_global_accumulator()
        self.reward_rate_bps = max(0, new_rate_bps)

    def fund_reward_pool(self, amount: int) -> None:
        """Add tokens to the reward pool."""
        if amount > 0:
            self.reward_pool_balance += amount

    def projected_runway_ledgers(self) -> Optional[int]:
        """Exact mirror of runway_guard::projected_runway_ledgers (None = infinite)."""
        if self.reward_rate_bps == 0 or self.total_deposited <= 0:
            return None
        if self.reward_pool_balance <= 0:
            return 0
        numerator = self.reward_pool_balance * BOOST_BPS_BASE * STELLAR_LEDGERS_PER_YEAR
        denominator = self.reward_rate_bps * self.total_deposited
        return numerator // denominator

    def effective_apr_bps(self) -> int:
        """Approximate realized APR in bps considering reward pool runway."""
        if self.total_deposited <= 0:
            return self.reward_rate_bps
        if self.reward_pool_balance <= 0:
            return 0
        return self.reward_rate_bps

    def position_value(self, user: str) -> int:
        """Current redeemable net value (after unstake fee) of user's shares."""
        shares = self.user_shares.get(user, 0)
        if shares <= 0 or self.total_shares <= 0:
            return 0
        gross = shares_to_amount(self.total_shares, self.total_deposited, shares)
        if shares == self.total_shares:
            return gross - mul_div_floor(gross, self.unstake_fee_bps, BPS_DENOMINATOR)
        fee = mul_div_floor(gross, self.unstake_fee_bps, BPS_DENOMINATOR)
        return gross - fee

    def snapshot(self) -> VaultSnapshot:
        """Capture current vault state and concentration metrics."""
        balances = sorted((s for s in self.user_shares.values() if s > 0), reverse=True)
        total = self.total_shares
        top1 = (balances[0] / total) if total > 0 and balances else 0.0
        top3 = (sum(balances[:3]) / total) if total > 0 and balances else 0.0
        runway_ledgers = self.projected_runway_ledgers()
        runway_days = (runway_ledgers / LEDGERS_PER_DAY) if runway_ledgers is not None else None
        return VaultSnapshot(
            ledger=self.current_ledger,
            total_deposited=self.total_deposited,
            total_shares=self.total_shares,
            share_price=self.share_price(),
            reward_rate_bps=self.reward_rate_bps,
            reward_pool_balance=self.reward_pool_balance,
            projected_runway_ledgers=runway_ledgers,
            projected_runway_days=runway_days,
            top1_concentration=top1,
            top3_concentration=top3,
            hhi=hhi_concentration(balances),
            gini=gini_coefficient(balances),
            active_stakers=len(balances),
        )
