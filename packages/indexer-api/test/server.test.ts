import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import Database from "better-sqlite3";
import { createIndexerApi } from "../src/server.js";

const schemaPath = new URL("../src/schema.sql", import.meta.url);
const schema = await (await import("node:fs/promises")).readFile(schemaPath, "utf8");

test("serves seeded read-only records with stable cursor pagination", async () => {
  const directory = mkdtempSync(join(tmpdir(), "vault-indexer-api-"));
  const databasePath = join(directory, "seed.db");
  const db = new Database(databasePath);
  db.exec(schema);
  db.prepare("INSERT INTO positions VALUES (?, ?, ?, ?)").run("G-user-a", "10", "20", 5);
  db.prepare("INSERT INTO positions VALUES (?, ?, ?, ?)").run("G-user-b", "15", "30", 6);
  db.prepare("INSERT INTO events VALUES (?, ?, ?, ?, ?)").run(1, "G-user-a", "deposit", 5, "{}");
  db.prepare("INSERT INTO claims VALUES (?, ?, ?, ?)").run(1, "G-user-a", "3", 5);
  db.prepare("INSERT INTO pool_stats VALUES (?, ?, ?, ?)").run(5, "20", "10", "100");
  db.close();

  const api = createIndexerApi({ databasePath });
  try {
    const query = `query($after: String) {
      positions(first: 1, after: $after) {
        edges { cursor node { user shares amount updatedLedger } }
        pageInfo { endCursor hasNextPage }
      }
      events(user: "G-user-a") { edges { node { type ledger } } }
      claims(user: "G-user-a") { edges { node { amount ledger } } }
      poolStats { edges { node { ledger totalStaked totalShares rewardBalance } } }
    }`;
    const first = await api.yoga.fetch("http://localhost/graphql", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ query }),
    });
    const firstBody = await first.json() as {
      data: { positions: { edges: Array<{ cursor: string; node: { user: string } }>; pageInfo: { hasNextPage: boolean } } };
    };
    assert.equal(firstBody.data.positions.edges[0]?.node.user, "G-user-a");
    assert.equal(firstBody.data.positions.pageInfo.hasNextPage, true);

    const second = await api.yoga.fetch("http://localhost/graphql", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ query, variables: { after: firstBody.data.positions.edges[0]?.cursor } }),
    });
    const secondBody = await second.json() as { data: { positions: { edges: Array<{ node: { user: string } }> } } };
    assert.equal(secondBody.data.positions.edges[0]?.node.user, "G-user-b");
  } finally {
    api.close();
    rmSync(directory, { recursive: true, force: true });
  }
});

test("GraphQL schema exposes no mutations and limits per-IP requests", async () => {
  const directory = mkdtempSync(join(tmpdir(), "vault-indexer-api-"));
  const databasePath = join(directory, "seed.db");
  const db = new Database(databasePath);
  db.exec(schema);
  db.close();
  const api = createIndexerApi({ databasePath, rateLimit: { requests: 1, windowMs: 60_000 } });
  const post = (query: string) => api.yoga.fetch("http://localhost/graphql", {
    method: "POST",
    headers: { "content-type": "application/json", "x-real-ip": "192.0.2.10" },
    body: JSON.stringify({ query }),
  });
  try {
    const mutation = await post("mutation { __typename }");
    assert.equal(mutation.status, 400);
    await post("{ __typename }");
    const limited = await post("{ __typename }");
    assert.equal(limited.status, 200);
    const body = await limited.json() as { errors?: Array<{ extensions?: { code?: string } }> };
    assert.equal(body.errors?.[0]?.extensions?.code, "RATE_LIMITED");
  } finally {
    api.close();
    rmSync(directory, { recursive: true, force: true });
  }
});
