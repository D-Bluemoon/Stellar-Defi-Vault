import { Keypair, StrKey } from "@stellar/stellar-sdk";

export interface SignableTransaction {
  hash(): Buffer;
  addSignature(publicKey: string, signature: string): void;
  sign(keypair: Keypair): void;
  toXDR(): string;
}

export interface StellarLedgerApp {
  getAppConfiguration(): Promise<{ hashSigningEnabled: boolean }>;
  getPublicKey(path: string, display: boolean): Promise<{ rawPublicKey: Buffer }>;
  signHash(path: string, hash: Buffer): Promise<{ signature: Buffer }>;
}

export interface TransactionSigner {
  address?: string;
  sign(transaction: SignableTransaction): Promise<string>;
}

export function createLocalSigner(secret: string): TransactionSigner {
  const keypair = Keypair.fromSecret(secret);
  return {
    address: keypair.publicKey(),
    async sign(transaction) {
      transaction.sign(keypair);
      return transaction.toXDR();
    },
  };
}

export function createUnsignedSigner(): TransactionSigner {
  return {
    async sign(transaction) {
      return transaction.toXDR();
    },
  };
}

export async function createLedgerSigner(
  app: StellarLedgerApp,
  path: string,
  confirmAddress: (address: string) => Promise<boolean>,
): Promise<TransactionSigner> {
  const configuration = await app.getAppConfiguration();
  if (!configuration.hashSigningEnabled) {
    throw new Error(
      "Ledger hash signing is disabled. Enable it in the Stellar app settings before continuing.",
    );
  }

  const { rawPublicKey } = await app.getPublicKey(path, true);
  const address = StrKey.encodeEd25519PublicKey(rawPublicKey);
  if (!(await confirmAddress(address))) {
    throw new Error("Ledger address confirmation did not match; transaction was not signed.");
  }

  return {
    address,
    async sign(transaction) {
      const { signature } = await app.signHash(path, transaction.hash());
      transaction.addSignature(address, signature.toString("base64"));
      return transaction.toXDR();
    },
  };
}
