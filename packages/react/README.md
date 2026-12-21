# @stellar-defi-vault/react

React hooks built on TanStack Query and the vault SDK client.

- Reads: `usePosition`, `usePoolConfig`, `usePendingReward` (refetch every 15s / 60s / 10s)
- Writes: `useDeposit`, `useClaim`, `useWithdraw`, exposing `status`:
  `idle | simulating | awaiting-signature | submitted | confirmed | failed`

Wrap your app in `QueryClientProvider` and `VaultProvider client={...}`, where the
client implements `VaultClient` (see `src/types.ts`). See [PLAYGROUND.md](./PLAYGROUND.md).

Test: `npm install && npm test` (RPC is mocked).
