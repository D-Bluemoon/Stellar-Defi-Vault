"""Shared protocol constants and exact integer math mirroring the Soroban contract.

Values match:
- ``src/constants.rs`` (`BPS_DENOMINATOR`, `LEDGERS_PER_DAY`, `LEDGERS_PER_WEEK`, `STELLAR_LEDGERS_PER_YEAR`)
- ``src/vault.rs`` (`BOOST_BPS_BASE`, `MAX_BOOST_TIERS`, `MAX_UNSTAKE_FEE_BPS`, `REFILL_ALERT_DAYS`, `YIELD_BUFFER_BPS`)
- ``src/reward_accumulator.rs`` (`ACCUMULATOR_SCALE`)
- ``src/balance/rewards.rs`` (`DEFAULT_TOKEN_DECIMALS`)
- ``src/math.rs`` (`mul_div_floor`, `mul_div_ceil`)
- ``src/balance/shares.rs`` (`amount_to_shares`, `shares_to_amount`)
- ``src/reward_math.rs`` (`reward_for_ledgers`)
"""

from __future__ import annotations

import math

# src/constants.rs
BPS_DENOMINATOR: int = 10_000
LEDGERS_PER_DAY: int = 17_280
LEDGERS_PER_WEEK: int = LEDGERS_PER_DAY * 7
STELLAR_LEDGERS_PER_YEAR: int = LEDGERS_PER_DAY * 365  # 6,307,200

# src/vault.rs
BOOST_BPS_BASE: int = 10_000
MAX_BOOST_TIERS: int = 5
MAX_UNSTAKE_FEE_BPS: int = 500
REFILL_ALERT_DAYS: int = 30
YIELD_BUFFER_BPS: int = 2_000

# src/reward_accumulator.rs
ACCUMULATOR_SCALE: int = 1_000_000_000_000  # 1e12

# src/balance/rewards.rs
DEFAULT_TOKEN_DECIMALS: int = 7
STROOPS_PER_TOKEN: int = 10**DEFAULT_TOKEN_DECIMALS


def mul_div_floor(a: int, b: int, c: int) -> int:
    """Compute floor(a * b / c) with arbitrary-precision integers (src/math.rs)."""
    if c == 0:
        raise ZeroDivisionError("division by zero in mul_div_floor")
    if a == 0 or b == 0:
        return 0
    return (a * b) // c


def mul_div_ceil(a: int, b: int, c: int) -> int:
    """Compute ceil(a * b / c) with arbitrary-precision integers (src/math.rs)."""
    if c == 0:
        raise ZeroDivisionError("division by zero in mul_div_ceil")
    if a == 0 or b == 0:
        return 0
    neg = (a < 0) ^ (b < 0) ^ (c < 0)
    q, r = divmod(abs(a) * abs(b), abs(c))
    if not neg and r != 0:
        q += 1
    elif neg and r != 0:
        # ceil(-7/2) = -3 = -(3)
        pass
    return -q if neg else q


def scale_amount(amount: int, from_decimals: int, to_decimals: int) -> int:
    """Scale token units between decimal precisions (src/balance/shares.rs)."""
    if from_decimals == to_decimals:
        return amount
    if from_decimals < to_decimals:
        return amount * (10 ** (to_decimals - from_decimals))
    return amount // (10 ** (from_decimals - to_decimals))


def amount_to_shares(
    total_shares: int,
    total_deposited: int,
    amount: int,
    token_decimals: int = DEFAULT_TOKEN_DECIMALS,
) -> int:
    """Convert a deposit amount into vault shares (src/balance/shares.rs)."""
    if total_shares == 0 or total_deposited == 0:
        return scale_amount(amount, token_decimals, DEFAULT_TOKEN_DECIMALS)
    return mul_div_floor(amount, total_shares, total_deposited)


def shares_to_amount(
    total_shares: int,
    total_deposited: int,
    shares: int,
) -> int:
    """Convert vault shares into underlying token amount (src/balance/shares.rs)."""
    if total_shares == 0:
        return 0
    return mul_div_floor(shares, total_deposited, total_shares)


def reward_for_ledgers(
    amount: int,
    rate_bps: int,
    elapsed_ledgers: int,
    multiplier_bps: int = BOOST_BPS_BASE,
    campaign_multiplier_bps: int = BOOST_BPS_BASE,
    season_multiplier_bps: int = BOOST_BPS_BASE,
) -> int:
    """Pure reward-accrual formula matching src/reward_math.rs."""
    if elapsed_ledgers == 0 or amount == 0:
        return 0
    effective_rate = mul_div_floor(rate_bps, multiplier_bps, BOOST_BPS_BASE)
    boosted_rate = mul_div_floor(effective_rate, campaign_multiplier_bps, BOOST_BPS_BASE)
    seasoned_rate = mul_div_floor(boosted_rate, season_multiplier_bps, BOOST_BPS_BASE)
    combined_denominator = BOOST_BPS_BASE * STELLAR_LEDGERS_PER_YEAR
    return mul_div_floor(amount, seasoned_rate * elapsed_ledgers, combined_denominator)


def gini_coefficient(balances: list[int]) -> float:
    """Compute Gini coefficient in [0, 1] over non-negative balances."""
    positive = sorted(b for b in balances if b > 0)
    n = len(positive)
    if n <= 1:
        return 0.0
    total = sum(positive)
    if total == 0:
        return 0.0
    weighted = sum((2 * (i + 1) - n - 1) * val for i, val in enumerate(positive))
    return weighted / (n * total)


def hhi_concentration(balances: list[int]) -> float:
    """Compute Herfindahl-Hirschman Index in [0, 1] (sum of squared share fractions)."""
    total = sum(b for b in balances if b > 0)
    if total <= 0:
        return 0.0
    return sum((b / total) ** 2 for b in balances if b > 0)
