import { strict as assert } from "node:assert";
import { test } from "node:test";
import { StrKey } from "@stellar/stellar-sdk";
import Str from "@ledgerhq/hw-app-str";
import { createLedgerSigner, type StellarLedgerApp } from "./operator-signing.js";

const rawPublicKey = Buffer.alloc(32, 7);
const address = StrKey.encodeEd25519PublicKey(rawPublicKey);

class MockTransport {
  signCalls = 0;
  hashSigningEnabled = true;

  decorateAppAPIMethods(): void {}

  async send(
    _cla: number,
    instruction: number,
    _p1: number,
    _p2: number,
    _data?: Buffer,
  ): Promise<Buffer> {
    if (instruction === 0x06) {
      return Buffer.from([this.hashSigningEnabled ? 1 : 0, 7, 9, 0, 0, 64, 0x90, 0]);
    }
    if (instruction === 0x02) {
      return Buffer.concat([rawPublicKey, Buffer.from([0x90, 0])]);
    }
    if (instruction === 0x08) {
      this.signCalls += 1;
      return Buffer.concat([Buffer.alloc(64, 3), Buffer.from([0x90, 0])]);
    }
    throw new Error(`Unexpected Ledger APDU instruction ${instruction}`);
  }
}

function mockApp(): { app: StellarLedgerApp; transport: MockTransport } {
  const transport = new MockTransport();
  return {
    app: new Str(transport as never) as unknown as StellarLedgerApp,
    transport,
  };
}

test("Ledger signer confirms the displayed address before signing", async () => {
  const { app, transport } = mockApp();
  const signer = await createLedgerSigner(app, "44'/148'/0'", async (actual) => actual === address);
  let attachedSignature = "";
  const transaction = {
    hash: () => Buffer.alloc(32, 1),
    addSignature: (_key: string, signature: string) => {
      attachedSignature = signature;
    },
    sign: () => assert.fail("Ledger must not use a local keypair"),
    toXDR: () => "signed-xdr",
  };

  assert.equal(await signer.sign(transaction), "signed-xdr");
  assert.equal(transport.signCalls, 1);
  assert.equal(attachedSignature, Buffer.alloc(64, 3).toString("base64"));
});

test("Ledger signer refuses a mismatched address without signing", async () => {
  const { app, transport } = mockApp();
  await assert.rejects(
    createLedgerSigner(app, "44'/148'/0'", async () => false),
    /address confirmation did not match/,
  );
  assert.equal(transport.signCalls, 0);
});

test("Ledger signer refuses hash signing disabled in the Stellar app", async () => {
  const { app, transport } = mockApp();
  transport.hashSigningEnabled = false;

  await assert.rejects(
    createLedgerSigner(app, "44'/148'/0'", async () => true),
    /hash signing is disabled/i,
  );
  assert.equal(transport.signCalls, 0);
});
