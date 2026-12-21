from __future__ import annotations

from collections.abc import Iterable, Sequence
from typing import Any


def share_price_series(snapshots: Sequence[Any]) -> "Any":
    import pandas as pd

    rows = []
    for snapshot in snapshots:
        if hasattr(snapshot, "ledger"):
            ledger = snapshot.ledger
            numerator = snapshot.price_numerator
            denominator = snapshot.price_denominator
        else:
            ledger = snapshot["ledger"]
            numerator = snapshot["price_numerator"]
            denominator = snapshot["price_denominator"]
        rows.append({
            "ledger": int(ledger),
            "share_price": numerator / denominator if denominator else 0.0,
        })
    return pd.DataFrame(rows).set_index("ledger")


def apy(rate_bps: Sequence[int] | int, *, periods_per_year: int = 1) -> "Any":
    """Convert a bps annual rate or a series of periodic rates to APY."""
    if isinstance(rate_bps, (int, float)):
        return (1.0 + float(rate_bps) / 10000.0 / periods_per_year) ** periods_per_year - 1.0

    import pandas as pd

    series = pd.Series(rate_bps, dtype="float64")
    periodic = series / 10000.0 / periods_per_year
    return (1.0 + periodic).pow(periods_per_year).sub(1.0)


def reward_history(entries: Sequence[Any]) -> "Any":
    import pandas as pd

    rows = []
    for entry in entries:
        if hasattr(entry, "changed_at_ledger"):
            rows.append({
                "ledger": entry.changed_at_ledger,
                "old_rate_bps": entry.old_rate_bps,
                "new_rate_bps": entry.new_rate_bps,
            })
        else:
            rows.append({
                "ledger": entry["changed_at_ledger"],
                "old_rate_bps": entry["old_rate_bps"],
                "new_rate_bps": entry["new_rate_bps"],
            })
    return pd.DataFrame(rows).set_index("ledger")


def _weights(values: Iterable[int | float]) -> "Any":
    import numpy as np

    weights = np.asarray(list(values), dtype="float64")
    if weights.size == 0:
        return weights
    return np.maximum(weights, 0.0)


def depositor_hhi(values: Iterable[int | float]) -> float:
    weights = _weights(values)
    total = float(weights.sum())
    if total <= 0:
        return 0.0
    shares = weights / total
    return float((shares * shares).sum())


def depositor_gini(values: Iterable[int | float]) -> float:
    weights = _weights(values)
    if weights.size == 0:
        return 0.0
    total = float(weights.sum())
    if total <= 0:
        return 0.0
    import numpy as np

    ordered = np.sort(weights)
    index = np.arange(1, ordered.size + 1)
    return float((2.0 * np.sum(index * ordered) / (ordered.size * total)) - (ordered.size + 1.0) / ordered.size)
