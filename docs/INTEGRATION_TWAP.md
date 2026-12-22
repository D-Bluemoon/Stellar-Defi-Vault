# Integrator notes: share-price TWAP

Spot share price can be moved within a ledger by donations or large actions. Do not price collateral from it.

- `record_price_observation()` (permissionless) checkpoints the accumulator. Keepers should call it regularly.
- `observe() -> (cumulative, ledger)` returns the accumulator (price x elapsed ledgers, price scaled by 1e7).
- `get_twap(window_ledgers)` returns the average price over the window. It reverts with `WindowTooLong` if history (64 checkpoints) does not reach back that far, and `ZeroWindow` for 0.
- A one-ledger spike barely moves a long window. Short windows follow the spot price.
