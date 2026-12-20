import { describe, expect, it, vi } from "vitest";
import {
  Account,
  Contract,
  Keypair,
  Networks,
  Operation,
  StrKey,
  TransactionBuilder,
  nativeToScVal,
  rpc,
  xdr,
} from "@stellar/stellar-sdk";
import { RpcClient, TransactionStatusUnknown, submitAndConfirm } from "./rpc.js";

function buildSignedDepositTx(user: Keypair, contractId: string, amount: bigint) {
  const contract = new Contract(contractId);
  const tx = new TransactionBuilder(new Account(user.publicKey(), "1"), {
    fee: "100",
    networkPassphrase: Networks.TESTNET,
  })
    .addOperation(
      contract.call(
        "deposit",
        nativeToScVal(user.publicKey(), { type: "address" }),
        nativeToScVal(amount, { type: "i128" }),
        xdr.ScVal.scvVoid(),
      ),
    )
    .setTimeout(60)
    .build();
  tx.sign(user);
  return tx;
}

describe("Mocked-RPC transaction flows", () => {
  const noopWait = async () => {};
  const contractId = StrKey.encodeContract(Buffer.alloc(32, 7));

  it("submits a deposit transaction and confirms after transient NOT_FOUND", async () => {
    const user = Keypair.random();
    const tx = buildSignedDepositTx(user, contractId, 10_000_000n);
    const hash = tx.hash().toString("hex");
    const send = vi.fn().mockResolvedValue({ status: "PENDING" });
    const poll = vi
      .fn()
      .mockResolvedValueOnce({
        status: rpc.Api.GetTransactionStatus.NOT_FOUND,
        txHash: hash,
        latestLedger: 100,
        latestLedgerCloseTime: 0,
        oldestLedger: 1,
        oldestLedgerCloseTime: 0,
      })
      .mockResolvedValueOnce({
        status: rpc.Api.GetTransactionStatus.SUCCESS,
        txHash: hash,
        ledger: 101,
      });

    const confirmed = await submitAndConfirm(tx, send, poll, { polls: 3, wait: noopWait });
    expect(confirmed.status).toBe(rpc.Api.GetTransactionStatus.SUCCESS);
    expect(confirmed.ledger).toBe(101);
    expect(send).toHaveBeenCalledTimes(1);
    expect(poll).toHaveBeenCalledTimes(2);
    expect(poll).toHaveBeenNthCalledWith(1, hash);
  });

  it("wraps an inner transaction in a sponsor fee-bump and enforces max-fee cap", async () => {
    const user = Keypair.random();
    const sponsor = Keypair.random();
    const innerTx = buildSignedDepositTx(user, contractId, 5_000_000n);
    const feeBump = TransactionBuilder.buildFeeBumpTransaction(
      sponsor,
      "500000",
      innerTx,
      Networks.TESTNET,
    );
    feeBump.sign(sponsor);

    const hash = feeBump.hash().toString("hex");
    const send = vi.fn().mockResolvedValue({ status: "PENDING" });
    const poll = vi.fn().mockResolvedValue({
      status: rpc.Api.GetTransactionStatus.SUCCESS,
      txHash: hash,
      ledger: 205,
    });

    const confirmed = await submitAndConfirm(feeBump, send, poll, { polls: 2, wait: noopWait });
    expect(confirmed.ledger).toBe(205);
    expect(BigInt(innerTx.fee)).toBeLessThanOrEqual(500_000n);
    expect(send).toHaveBeenCalledWith(feeBump);
  });

  it("throws on failed on-chain execution and unknown status on exhausted polls", async () => {
    const user = Keypair.random();
    const tx = new TransactionBuilder(new Account(user.publicKey(), "1"), {
      fee: "100",
      networkPassphrase: Networks.TESTNET,
    })
      .addOperation(Operation.manageData({ name: "k", value: "v" }))
      .setTimeout(30)
      .build();
    tx.sign(user);

    await expect(
      submitAndConfirm(
        tx,
        async () => ({ status: "PENDING" }),
        async () => ({ status: rpc.Api.GetTransactionStatus.FAILED, ledger: 300 }) as never,
        { polls: 2, wait: noopWait },
      ),
    ).rejects.toThrow(/failed in ledger 300/);

    await expect(
      submitAndConfirm(
        tx,
        async () => {
          throw { code: "ETIMEDOUT" };
        },
        async () => ({ status: rpc.Api.GetTransactionStatus.NOT_FOUND }) as never,
        { polls: 2, wait: noopWait },
      ),
    ).rejects.toBeInstanceOf(TransactionStatusUnknown);
  });

  it("routes RpcClient reads across backup endpoints on transient RPC failures", async () => {
    const client = new RpcClient("https://primary.example");
    const backupServer = {
      getLatestLedger: vi.fn().mockResolvedValue({ sequence: 42 }),
    };
    const primaryServer = {
      getLatestLedger: vi.fn().mockRejectedValue({ response: { status: 503 } }),
    };

    const internal = client as unknown as {
      urls: string[];
      servers: Map<string, unknown>;
    };
    internal.urls.push("https://backup.example");
    internal.servers.set("https://primary.example", primaryServer);
    internal.servers.set("https://backup.example", backupServer);

    const latest = await client.getLatestLedger();
    expect(latest.sequence).toBe(42);
    expect(primaryServer.getLatestLedger).toHaveBeenCalledTimes(1);
    expect(backupServer.getLatestLedger).toHaveBeenCalledTimes(1);
  });
});
