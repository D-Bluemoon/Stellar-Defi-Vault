import pytest

from stellar_defi_vault import (
    VaultClient,
    apy,
    depositor_gini,
    depositor_hhi,
)


class MockRPC:
    def __init__(self):
        self.calls = []

    def invoke_contract(self, contract_id, method, args):
        self.calls.append((contract_id, method, args))
        values = {
            "position_of": {
                "amount": 12500000,
                "staked_at_ledger": 100,
                "last_claim_ledger": 125,
            },
            "get_pool_config": {
                "admin": "GADMIN",
                "stake_token": "CTOKEN",
                "reward_token": "CTOKEN",
                "reward_rate_bps": 500,
                "paused": False,
            },
            "pool_stats": {
                "total_staked": 50000000,
                "total_stakers": 4,
                "reward_rate_bps": 500,
                "reward_token_balance": 100000000,
                "paused": False,
                "total_rewards_paid": 2500000,
            },
            "get_share_price_history": [
                {"price_numerator": 105, "price_denominator": 100, "ledger": 100},
                {"price_numerator": 110, "price_denominator": 100, "ledger": 200},
            ],
            "get_reward_rate_history": [
                {"old_rate_bps": 400, "new_rate_bps": 500, "changed_at_ledger": 200},
            ],
            "get_top_depositors": [
                ("GONE", 40),
                ("GTWO", 30),
                ("GTHREE", 30),
            ],
            "get_events": {
                "events": [
                    {
                        "type": "contract",
                        "ledger": 200,
                        "ledgerClosedAt": "2024-01-01T00:00:00Z",
                        "contractId": "CPOOL",
                        "topic": ["deposit"],
                        "value": "100",
                    }
                ]
            },
        }
        if method == "get_events":
            return values[method]
        if method not in values:
            raise AssertionError(method)
        return values[method]


@pytest.fixture
def client():
    return VaultClient(rpc_url="https://rpc.test", contract_id="CPOOL", rpc=MockRPC())


def test_typed_reads(client):
    position = client.position_of("GUSER")
    assert position.amount == 12500000
    assert position.staked_at_ledger == 100

    config = client.pool_config()
    assert config.reward_rate_bps == 500
    assert not config.paused

    stats = client.pool_stats()
    assert stats.total_staked == 50000000


def test_pandas_frames(client):
    assert client.positions_frame(["GUSER"]).loc[0, "amount"] == 12500000
    assert client.pool_stats_frame().loc[0, "total_stakers"] == 4
    assert client.share_price_history_frame().loc[100, "share_price"] == 1.05
    assert client.reward_rate_history_frame().loc[0, "new_rate_bps"] == 500
    assert client.top_depositors_frame().shape == (3, 2)


def test_events(client):
    events = client.events()
    assert events[0].ledger == 200
    assert events[0].topic == ("deposit",)
    assert client.events_frame().loc[0, "value"] == "100"


def test_analytics():
    assert apy(500) == pytest.approx(0.05)
    assert depositor_hhi([40, 30, 30]) == pytest.approx(0.34)
    assert depositor_gini([100, 0]) == pytest.approx(0.5)
