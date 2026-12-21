from __future__ import annotations

from typing import Any, Iterable, Mapping, Sequence

try:
    from stellar_sdk import Network, SorobanServer
    from stellar_sdk.contract import ContractClient
    from stellar_sdk import scval
except ImportError:  # SDK is a required dependency; keep imports useful for mocked tests.
    SorobanServer = None
    ContractClient = None
    scval = None
    Network = None

from .models import (
    PoolConfig,
    PoolStats,
    Position,
    RateHistoryEntry,
    SharePriceSnapshot,
    VaultEvent,
)


def _address(value: Any) -> str:
    if value is None:
        return ""
    if isinstance(value, str):
        return value
    if hasattr(value, "address"):
        return str(value.address)
    if isinstance(value, Mapping):
        return str(value.get("address", value.get("contract", "")))
    return str(value)


def _mapping(value: Any) -> Mapping[str, Any]:
    if isinstance(value, Mapping):
        return value
    if hasattr(value, "model_dump"):
        return value.model_dump(by_alias=True)
    if hasattr(value, "__dict__"):
        return vars(value)
    if isinstance(value, Sequence) and not isinstance(value, (str, bytes)):
        return {}
    return {}


class VaultClient:
    """Read-only client for a Stellar DeFi Vault contract."""

    def __init__(
        self,
        rpc_url: str = "https://soroban-testnet.stellar.org",
        contract_id: str = "",
        *,
        rpc: Any | None = None,
        network_passphrase: str | None = None,
    ) -> None:
        self.rpc_url = rpc_url
        self.contract_id = contract_id
        self.network_passphrase = network_passphrase
        if rpc is not None:
            self.rpc = rpc
        elif ContractClient is not None:
            passphrase = network_passphrase or (
                Network.TESTNET_NETWORK_PASSPHRASE if Network is not None else ""
            )
            self.rpc = ContractClient(contract_id, rpc_url, passphrase)
        else:
            self.rpc = None

    def _read(self, method: str, *args: Any) -> Any:
        rpc = self.rpc
        if rpc is None:
            raise RuntimeError("A Stellar RPC client is required")

        if ContractClient is not None and isinstance(rpc, ContractClient):
            parameters = []
            for arg in args:
                if isinstance(arg, str) and (arg.startswith("G") or arg.startswith("C")):
                    parameters.append(scval.to_address(arg))
                elif isinstance(arg, bool):
                    parameters.append(scval.to_bool(arg))
                elif isinstance(arg, int):
                    parameters.append(scval.to_uint32(arg) if arg >= 0 and arg <= 0xFFFFFFFF else scval.to_int128(arg))
                else:
                    raise TypeError(f"Unsupported RPC argument type: {type(arg).__name__}")
            assembled = rpc.invoke(
                method,
                parameters,
                parse_result_xdr_fn=scval.to_native,
                simulate=True,
                restore=True,
            )
            return assembled.result()

        # Mock-friendly protocol used by tests and lightweight integrations.
        for candidate_name in ("invoke_contract", "invoke", "call"):
            candidate = getattr(rpc, candidate_name, None)
            if callable(candidate):
                try:
                    return candidate(self.contract_id, method, list(args))
                except TypeError:
                    try:
                        return candidate(method, list(args))
                    except TypeError:
                        pass

        if callable(rpc):
            return rpc(self.contract_id, method, list(args))
        raise NotImplementedError(
            "RPC client must implement invoke_contract(contract_id, method, args), "
            "invoke(method, args), call(method, args), or be callable"
        )

    def position_of(self, user: str) -> Position | None:
        raw = self._read("position_of", user)
        if raw in (None, [], {}):
            return None
        if isinstance(raw, Sequence) and not isinstance(raw, (str, bytes)):
            raw = raw[0] if len(raw) else None
        data = _mapping(raw)
        if not data:
            return None
        return Position(
            amount=int(data.get("amount", 0)),
            staked_at_ledger=int(data.get("staked_at_ledger", data.get("stakedAtLedger", 0))),
            last_claim_ledger=int(data.get("last_claim_ledger", data.get("lastClaimLedger", 0))),
        )

    def positions_frame(self, users: Iterable[str]) -> "Any":
        import pandas as pd

        rows = []
        for user in users:
            position = self.position_of(user)
            rows.append({
                "user": user,
                "amount": position.amount if position else 0,
                "staked_at_ledger": position.staked_at_ledger if position else 0,
                "last_claim_ledger": position.last_claim_ledger if position else 0,
            })
        return pd.DataFrame(rows, columns=["user", "amount", "staked_at_ledger", "last_claim_ledger"])

    def pool_config(self) -> PoolConfig:
        raw = self._read("get_pool_config")
        data = _mapping(raw)
        if not data and isinstance(raw, Sequence) and not isinstance(raw, (str, bytes)):
            names = ("admin", "stake_token", "reward_token", "reward_rate_bps", "paused")
            data = dict(zip(names, raw))
        return PoolConfig(
            admin=_address(data.get("admin")),
            stake_token=_address(data.get("stake_token", data.get("stakeToken"))),
            reward_token=_address(data.get("reward_token", data.get("rewardToken"))),
            reward_rate_bps=int(data.get("reward_rate_bps", data.get("rewardRateBps", 0))),
            paused=bool(data.get("paused", False)),
        )

    def pool_stats(self) -> PoolStats:
        raw = self._read("pool_stats")
        data = _mapping(raw)
        if not data and isinstance(raw, Sequence) and not isinstance(raw, (str, bytes)):
            names = ("total_staked", "total_stakers", "reward_rate_bps", "reward_token_balance", "paused", "total_rewards_paid")
            data = dict(zip(names, raw))
        return PoolStats(
            total_staked=int(data.get("total_staked", data.get("totalStaked", 0))),
            total_stakers=int(data.get("total_stakers", data.get("totalStakers", 0))),
            reward_rate_bps=int(data.get("reward_rate_bps", data.get("rewardRateBps", 0))),
            reward_token_balance=int(data.get("reward_token_balance", data.get("rewardTokenBalance", 0))),
            paused=bool(data.get("paused", False)),
            total_rewards_paid=int(data.get("total_rewards_paid", data.get("totalRewardsPaid", 0))),
        )

    def pool_stats_frame(self) -> "Any":
        import pandas as pd

        stats = self.pool_stats()
        return pd.DataFrame([{
            "total_staked": stats.total_staked,
            "total_stakers": stats.total_stakers,
            "reward_rate_bps": stats.reward_rate_bps,
            "reward_token_balance": stats.reward_token_balance,
            "paused": stats.paused,
            "total_rewards_paid": stats.total_rewards_paid,
        }])

    def config_frame(self) -> "Any":
        import pandas as pd

        config = self.pool_config()
        return pd.DataFrame([{
            "admin": config.admin,
            "stake_token": config.stake_token,
            "reward_token": config.reward_token,
            "reward_rate_bps": config.reward_rate_bps,
            "paused": config.paused,
        }])

    def position_frame(self, user: str) -> "Any":
        return self.positions_frame([user])

    def events_frame(
        self,
        start_ledger: int | None = None,
        end_ledger: int | None = None,
        cursor: str | None = None,
        limit: int | None = None,
    ) -> "Any":
        import pandas as pd

        events = self.events(start_ledger, end_ledger, cursor, limit)
        return pd.DataFrame([
            {
                "type": event.type,
                "ledger": event.ledger,
                "ledger_closed_at": event.ledger_closed_at,
                "contract_id": event.contract_id,
                "topic": event.topic,
                "value": event.value,
            }
            for event in events
        ])

    def share_price_history(self) -> list[SharePriceSnapshot]:
        raw = self._read("get_share_price_history")
        if raw is None:
            return []
        result = []
        for item in raw if isinstance(raw, Sequence) and not isinstance(raw, (str, bytes)) else []:
            data = _mapping(item)
            if isinstance(item, Sequence) and not isinstance(item, (str, bytes)):
                data = dict(zip(("price_numerator", "price_denominator", "ledger"), item))
            result.append(SharePriceSnapshot(
                price_numerator=int(data.get("price_numerator", data.get("priceNumerator", 0))),
                price_denominator=int(data.get("price_denominator", data.get("priceDenominator", 1))),
                ledger=int(data.get("ledger", 0)),
            ))
        return result

    def reward_rate_history(self) -> list[RateHistoryEntry]:
        raw = self._read("get_reward_rate_history")
        result = []
        for item in raw if isinstance(raw, Sequence) and not isinstance(raw, (str, bytes)) else []:
            data = _mapping(item)
            if isinstance(item, Sequence) and not isinstance(item, (str, bytes)):
                data = dict(zip(("old_rate_bps", "new_rate_bps", "changed_at_ledger", "changed_by"), item))
            result.append(RateHistoryEntry(
                old_rate_bps=int(data.get("old_rate_bps", data.get("oldRateBps", 0))),
                new_rate_bps=int(data.get("new_rate_bps", data.get("newRateBps", 0))),
                changed_at_ledger=int(data.get("changed_at_ledger", data.get("changedAtLedger", 0))),
                changed_by=_address(data.get("changed_by", data.get("changedBy"))) or None,
            ))
        return result

    def reward_rate_history_frame(self) -> "Any":
        import pandas as pd

        entries = self.reward_rate_history()
        return pd.DataFrame([
            {
                "ledger": entry.changed_at_ledger,
                "old_rate_bps": entry.old_rate_bps,
                "new_rate_bps": entry.new_rate_bps,
                "changed_by": entry.changed_by,
            }
            for entry in entries
        ])

    def share_price_history_frame(self) -> "Any":
        from .analytics import share_price_series

        return share_price_series(self.share_price_history())

    def top_depositors(self, limit: int = 50) -> list[tuple[str, int]]:
        raw = self._read("get_top_depositors", limit)
        result = []
        for item in raw if isinstance(raw, Sequence) and not isinstance(raw, (str, bytes)) else []:
            if isinstance(item, Sequence) and not isinstance(item, (str, bytes)):
                result.append((_address(item[0]), int(item[1])))
            elif isinstance(item, Mapping):
                result.append((_address(item.get("address", item.get("depositor"))), int(item.get("amount", 0))))
        return result

    def top_depositors_frame(self, limit: int = 50) -> "Any":
        import pandas as pd

        rows = [{"address": address, "amount": amount} for address, amount in self.top_depositors(limit)]
        return pd.DataFrame(rows, columns=["address", "amount"])

    def events(
        self,
        start_ledger: int | None = None,
        end_ledger: int | None = None,
        cursor: str | None = None,
        limit: int | None = None,
    ) -> list[VaultEvent]:
        rpc = self.rpc
        if hasattr(rpc, "get_events"):
            response = rpc.get_events(
                start_ledger=start_ledger,
                end_ledger=end_ledger,
                filters=None,
                cursor=cursor,
                limit=limit,
            )
            data = _mapping(response)
            items = data.get("events", getattr(response, "events", []))
        else:
            items = self._read("get_events", {
                "start_ledger": start_ledger,
                "end_ledger": end_ledger,
                "cursor": cursor,
                "limit": limit,
            })
            if isinstance(items, Mapping):
                items = items.get("events", [])

        result = []
        for item in items:
            data = _mapping(item)
            topic = data.get("topic", getattr(item, "topic", ()) or ())
            if not isinstance(topic, tuple):
                topic = tuple(topic)
            result.append(VaultEvent(
                type=str(data.get("type", data.get("event_type", ""))),
                ledger=int(data.get("ledger", 0)),
                ledger_closed_at=data.get("ledgerClosedAt", data.get("ledger_closed_at")),
                contract_id=str(data.get("contractId", data.get("contract_id", self.contract_id))),
                topic=topic,
                value=str(data.get("value", "")),
                cursor=data.get("cursor"),
            ))
        return result
