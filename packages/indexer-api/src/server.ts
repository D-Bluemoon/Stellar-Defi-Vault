import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import Database from "better-sqlite3";
import { GraphQLError } from "graphql";
import { createYoga, createSchema } from "graphql-yoga";
import depthLimit from "graphql-depth-limit";
import { createComplexityLimitRule, simpleEstimator } from "graphql-query-complexity";

type ApiOptions = {
  databasePath?: string;
  rateLimit?: { requests: number; windowMs: number };
};

type Context = { db: Database.Database };
type PositionRow = { user: string; shares: string; amount: string; updated_ledger: number };
type EventRow = { id: number; user: string; type: string; ledger: number; data: string };
type ClaimRow = { id: number; user: string; amount: string; ledger: number };
type PoolStatRow = {
  ledger: number;
  total_staked: string;
  total_shares: string;
  reward_balance: string;
};
type Page<T> = {
  edges: Array<{ cursor: string; node: T }>;
  pageInfo: { endCursor: string | null; hasNextPage: boolean };
};

const MAX_PAGE_SIZE = 100;
const MAX_DEPTH = 8;
const MAX_COMPLEXITY = 500;
const DEFAULT_RATE_LIMIT = { requests: 120, windowMs: 60_000 };
const schemaPath = fileURLToPath(new URL("./schema.graphql", import.meta.url));

function decodeCursor(cursor: string, field: string): string {
  let decoded: string;
  try {
    decoded = Buffer.from(cursor, "base64url").toString("utf8");
  } catch {
    throw new GraphQLError("Invalid pagination cursor");
  }
  const prefix = `${field}:`;
  if (!decoded.startsWith(prefix) || decoded.length === prefix.length) {
    throw new GraphQLError("Pagination cursor does not match this connection");
  }
  return decoded.slice(prefix.length);
}

function encodeCursor(field: string, value: string | number): string {
  return Buffer.from(`${field}:${value}`).toString("base64url");
}

function page<T>(
  rows: T[],
  first: number,
  field: string,
  key: (row: T) => string | number,
): Page<T> {
  const hasNextPage = rows.length > first;
  const selected = rows.slice(0, first);
  const edges = selected.map((node) => ({
    cursor: encodeCursor(field, key(node)),
    node,
  }));
  return {
    edges,
    pageInfo: {
      endCursor: edges.length ? edges[edges.length - 1]!.cursor : null,
      hasNextPage,
    },
  };
}

function pageSize(first: number | null | undefined): number {
  const size = first ?? 50;
  if (!Number.isInteger(size) || size < 0) {
    throw new GraphQLError("first must be a non-negative integer");
  }
  return Math.min(size, MAX_PAGE_SIZE);
}

export function createIndexerApi(options: ApiOptions = {}) {
  const databasePath = options.databasePath ?? process.env.INDEXER_DATABASE ?? "indexer.db";
  const db = new Database(databasePath, { readonly: true, fileMustExist: true });
  const rates = new Map<string, { startedAt: number; count: number }>();
  const limit = options.rateLimit ?? DEFAULT_RATE_LIMIT;
  const schema = createSchema({
    typeDefs: readFileSync(schemaPath, "utf8"),
    resolvers: {
      Query: {
        positions: (
          _root: unknown,
          args: { user?: string; first?: number; after?: string },
          context: Context,
        ) => {
          const first = pageSize(args.first);
          const after = args.after ? decodeCursor(args.after, "position") : undefined;
          const clauses: string[] = [];
          const values: string[] = [];
          if (args.user) {
            clauses.push("user = ?");
            values.push(args.user);
          }
          if (after) {
            clauses.push("user > ?");
            values.push(after);
          }
          const where = clauses.length ? `WHERE ${clauses.join(" AND ")}` : "";
          const rows = context.db
            .prepare(
              `SELECT user, shares, amount, updated_ledger FROM positions ${where} ORDER BY user ASC LIMIT ?`,
            )
            .all(...values, first + 1) as PositionRow[];
          return page(rows.map((row) => ({
            user: row.user,
            shares: row.shares,
            amount: row.amount,
            updatedLedger: row.updated_ledger,
          })), first, "position", (row) => row.user);
        },
        events: (
          _root: unknown,
          args: { user: string; first?: number; after?: string },
          context: Context,
        ) => {
          const first = pageSize(args.first);
          const after = args.after ? Number(decodeCursor(args.after, "event")) : 0;
          if (!Number.isSafeInteger(after) || after < 0) throw new GraphQLError("Invalid event cursor");
          const rows = context.db
            .prepare(
              "SELECT id, user, type, ledger, data FROM events WHERE user = ? AND id > ? ORDER BY id ASC LIMIT ?",
            )
            .all(args.user, after, first + 1) as EventRow[];
          return page(rows, first, "event", (row) => row.id);
        },
        claims: (
          _root: unknown,
          args: { user: string; first?: number; after?: string },
          context: Context,
        ) => {
          const first = pageSize(args.first);
          const after = args.after ? Number(decodeCursor(args.after, "claim")) : 0;
          if (!Number.isSafeInteger(after) || after < 0) throw new GraphQLError("Invalid claim cursor");
          const rows = context.db
            .prepare(
              "SELECT id, user, amount, ledger FROM claims WHERE user = ? AND id > ? ORDER BY id ASC LIMIT ?",
            )
            .all(args.user, after, first + 1) as ClaimRow[];
          return page(rows, first, "claim", (row) => row.id);
        },
        poolStats: (
          _root: unknown,
          args: { first?: number; after?: string },
          context: Context,
        ) => {
          const first = pageSize(args.first);
          const after = args.after ? Number(decodeCursor(args.after, "pool-stat")) : 0;
          if (!Number.isSafeInteger(after) || after < 0) throw new GraphQLError("Invalid pool-stat cursor");
          const rows = context.db
            .prepare(
              "SELECT ledger, total_staked, total_shares, reward_balance FROM pool_stats WHERE ledger > ? ORDER BY ledger ASC LIMIT ?",
            )
            .all(after, first + 1) as PoolStatRow[];
          return page(rows.map((row) => ({
            ledger: row.ledger,
            totalStaked: row.total_staked,
            totalShares: row.total_shares,
            rewardBalance: row.reward_balance,
          })), first, "pool-stat", (row) => row.ledger);
        },
      },
    },
  });

  const yoga = createYoga<Context>({
    schema,
    validationRules: [
      depthLimit(MAX_DEPTH),
      createComplexityLimitRule(MAX_COMPLEXITY, {
        estimators: [simpleEstimator({ defaultComplexity: 1 })],
      }),
    ],
    context: ({ request }) => {
      const forwarded = request.headers.get("x-forwarded-for");
      const ip = (
        request.headers.get("x-real-ip") ||
        forwarded?.split(",")[0] ||
        "unknown"
      ).trim();
      const now = Date.now();
      const rate = rates.get(ip);
      if (!rate || now - rate.startedAt >= limit.windowMs) {
        rates.set(ip, { startedAt: now, count: 1 });
      } else {
        rate.count += 1;
        if (rate.count > limit.requests) {
          throw new GraphQLError("Rate limit exceeded", { extensions: { code: "RATE_LIMITED" } });
        }
      }
      if (rates.size > 10_000) {
        for (const [key, value] of rates) {
          if (now - value.startedAt >= limit.windowMs) rates.delete(key);
        }
      }
      return { db };
    },
  });

  return { yoga, close: () => db.close() };
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const api = createIndexerApi();
  const port = Number(process.env.PORT ?? "4000");
  const server = createServer(api.yoga);
  server.listen(port, () =>
    console.log(`Read-only GraphQL API listening on http://localhost:${port}/graphql`),
  );
  const shutdown = () => server.close(() => {
    api.close();
    process.exitCode = 0;
  });
  process.once("SIGINT", shutdown);
  process.once("SIGTERM", shutdown);
}
