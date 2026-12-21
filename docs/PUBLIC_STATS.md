# Public stats page

`scripts/public-stats.ts` writes a static page and a JSON file with the pool's
public numbers. It needs no backend, wallet or tracking, so anyone can host the
output.

```bash
CONTRACT_ID=C... npx tsx scripts/public-stats.ts
```

It writes `public-stats/index.html` and `public-stats/stats.json`. The page
shows the total value locked, reward rate, projected runway, mode (normal,
paused or insolvency) and the solvency report. Every page carries the ledger
and the time the data was read. When the data is older than
`STALE_AFTER_SECONDS` (default 7200), a banner says so.

Fields a deployment does not expose show as `n/a`. The last upgrade and the
full configuration are not readable from a view function, so they are not shown.

## Publishing

The `Public Stats` workflow runs hourly and publishes the page to GitHub Pages.
Set the repository variable `CONTRACT_ID` (and `RPC_URL` for another network)
and enable Pages with the GitHub Actions source.
