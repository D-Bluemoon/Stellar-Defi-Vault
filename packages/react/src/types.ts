/** Minimal client surface the hooks need. Implemented by the vault SDK client. */
export interface Position {
  shares: bigint;
  assets: bigint;
}

export interface PoolConfig {
  rewardRate: bigint;
  feeBps: number;
  minStake: bigint;
}

export interface TxResult {
  hash: string;
}

export interface VaultClient {
  getPosition(user: string): Promise<Position>;
  getPoolConfig(): Promise<PoolConfig>;
  getPendingReward(user: string): Promise<bigint>;
  /** Simulate the call; throws on failure. */
  simulate(method: "deposit" | "claim" | "withdraw", args: bigint[]): Promise<void>;
  /** Ask the wallet to sign and submit; resolves once submitted. */
  signAndSubmit(method: "deposit" | "claim" | "withdraw", args: bigint[]): Promise<TxResult>;
  /** Resolves when the transaction is confirmed on-ledger; throws if it failed. */
  waitForConfirmation(hash: string): Promise<void>;
}

export type TxStatus =
  | "idle"
  | "simulating"
  | "awaiting-signature"
  | "submitted"
  | "confirmed"
  | "failed";
