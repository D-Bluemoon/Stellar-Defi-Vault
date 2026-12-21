from dataclasses import dataclass
from typing import Optional


@dataclass(frozen=True)
class Position:
    amount: int
    staked_at_ledger: int
    last_claim_ledger: int


@dataclass(frozen=True)
class PoolConfig:
    admin: str
    stake_token: str
    reward_token: str
    reward_rate_bps: int
    paused: bool


@dataclass(frozen=True)
class PoolStats:
    total_staked: int
    total_stakers: int
    reward_rate_bps: int
    reward_token_balance: int
    paused: bool
    total_rewards_paid: int


@dataclass(frozen=True)
class SharePriceSnapshot:
    price_numerator: int
    price_denominator: int
    ledger: int

    @property
    def price(self) -> float:
        return self.price_numerator / self.price_denominator if self.price_denominator else 0.0


@dataclass(frozen=True)
class RateHistoryEntry:
    old_rate_bps: int
    new_rate_bps: int
    changed_at_ledger: int
    changed_by: Optional[str] = None


@dataclass(frozen=True)
class VaultEvent:
    type: str
    ledger: int
    ledger_closed_at: Optional[str]
    contract_id: str
    topic: tuple
    value: str
    cursor: Optional[str] = None
