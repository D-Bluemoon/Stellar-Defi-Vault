# Example vault deposit

Run `npm ci` and `npm run dev` from this directory. Open the displayed address
and choose **Connect wallet**. The Stellar Wallets Kit v2 modal offers Varial
(formerly Freighter), LOBSTR, xBull, and Albedo.

The example defaults to Stellar Testnet at `https://soroban-testnet.stellar.org`.
Copy `.env.example` to `.env` to configure the public RPC URL and network
passphrase. Set the wallet to the same network before signing. Some wallets
support only specific networks.

Enter a vault ID and an amount in the stake token's base units. With fee-bump
sponsorship selected, the wallet signs the inner deposit and the configured
relayer receives the signed XDR. See [Fee-bump sponsorship](../../docs/SPONSORSHIP.md).

The production build and wallet API integration were checked locally. Live
wallet connections and deposit approvals require browser wallets and remain
untested.

## End-to-end tests

The Playwright suite lives in `e2e/`. It starts the dev server itself:

```bash
npm ci
cd e2e
npm install
npx playwright install chromium
npx playwright test
```

The `Frontend E2E` workflow runs it on changes under `examples/frontend` and
nightly. A failed run uploads the traces and screenshots as the
`playwright-failure` artifact.

The current tests cover the page before a wallet is connected. The flows that
need a wallet (connect, deposit, rejected signature, wrong network) need a
scripted wallet provider and are not covered yet.

## Accessibility and translations

The page is checked with axe-core in the e2e suite. See
[docs/FRONTEND_ACCESSIBILITY.md](../../docs/FRONTEND_ACCESSIBILITY.md) for the
manual keyboard and screen reader pass. Strings live in `locales/`, with English
and Spanish shipped. See [docs/FRONTEND_I18N.md](../../docs/FRONTEND_I18N.md)
for how to add a language.
