# Ledger signing with `vaultctl`

`vaultctl sign` provides the `local`, `ledger`, and `unsigned` signer modes for a
prebuilt transaction envelope:

```sh
npm run vaultctl -- --xdr "$TX_XDR" --network testnet --signer ledger sign
```

Use `--path "44'/148'/0'"` to select the Ledger account (the default path is
`44'/148'/0'`). The Stellar app displays the selected address, and `vaultctl`
requires the operator to type the matching address before signing. `--signer
local` reads `STELLAR_SECRET_KEY`; `--signer unsigned` (the default) outputs
the unchanged transaction XDR. The sign command only returns XDR; it does not
submit a transaction.

The current Ledger Stellar application supports transaction and hash signing.
The current `@ledgerhq/hw-app-str` API exposes `getAppConfiguration`,
`getPublicKey`, and `signHash`. Hash signing must be enabled in the Stellar app
settings. `vaultctl` signs the transaction hash because Soroban invocation
details cannot be reviewed from a generic hash. The device can confirm the
account and approve the hash, but it does **not** show the contract ID, method,
arguments, or resulting authorization scope. This is blind signing: inspect
the XDR and simulate/verify the operation independently before approving it.
Address confirmation is not transaction confirmation.

Hardware API support was checked against the current
[Ledger Stellar app](https://github.com/LedgerHQ/app-stellar) and
[`@ledgerhq/hw-app-str`](https://github.com/LedgerHQ/ledger-live/tree/develop/libs/ledgerjs/packages/hw-app-str).
Mock signer tests cover address rejection and disabled hash signing.
