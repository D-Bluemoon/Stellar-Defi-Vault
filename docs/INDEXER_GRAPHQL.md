# Reference indexer GraphQL API

The read-only API in `packages/indexer-api` serves an SQLite indexer database
over HTTP at `/graphql`. It supports cursor-paginated positions, per-user
events, per-user claims, and pool-stat time series. The schema is
[`packages/indexer-api/src/schema.graphql`](../packages/indexer-api/src/schema.graphql);
the required database tables and indexes are
[`packages/indexer-api/src/schema.sql`](../packages/indexer-api/src/schema.sql).
All amounts are strings so Soroban `i128` values are not rounded by JavaScript.

The API opens the database read-only, defines no GraphQL mutation type, caps
page sizes at 100, limits query depth to 8 and complexity to 500, and enforces a
per-IP fixed-window limit (120 requests/minute by default). When deployed
behind a reverse proxy, configure it to overwrite `X-Real-IP` or
`X-Forwarded-For`; do not accept those headers from untrusted clients.

## Run

```sh
cd packages/indexer-api
npm install
INDEXER_DATABASE=C:\data\vault-indexer.db npm start
```

The API intentionally does not write or ingest indexer data. The event indexer
owns database updates; this service only exposes the documented read schema.

## Example

```graphql
query Positions($after: String) {
  positions(user: "G...", first: 25, after: $after) {
    edges { cursor node { user shares amount updatedLedger } }
    pageInfo { endCursor hasNextPage }
  }
}
```
