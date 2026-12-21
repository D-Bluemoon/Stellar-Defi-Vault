/**
 * Static public stats page (issue #1120).
 *
 * Reads the vault's public view functions over Soroban RPC and writes a
 * self-contained `index.html` plus `stats.json`. Nothing here needs a wallet,
 * a backend, a script from another site or any tracking, so the output can be
 * hosted anywhere (the Public Stats workflow publishes it to GitHub Pages).
 *
 *   CONTRACT_ID=C... npx tsx scripts/public-stats.ts
 *
 * Environment: CONTRACT_ID (required), RPC_URL, NETWORK_PASSPHRASE, DECIMALS
 * (default 7), OUT_DIR (default public-stats) and STALE_AFTER_SECONDS (default
 * 7200, after which the page shows a stale data banner).
 */

import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import {
  Account,
  Contract,
  Networks,
  StrKey,
  TransactionBuilder,
  rpc,
  scValToNative,
} from "@stellar/stellar-sdk";
import { retryRpc, rpcUrls } from "./rpc.js";

const contractId = process.env.CONTRACT_ID ?? "";
const rpcUrl = process.env.RPC_URL ?? "https://soroban-testnet.stellar.org";
const passphrase = process.env.NETWORK_PASSPHRASE ?? Networks.TESTNET;
const decimals = Number(process.env.DECIMALS ?? "7");
const outDir = process.env.OUT_DIR ?? "public-stats";
const staleAfterSeconds = Number(process.env.STALE_AFTER_SECONDS ?? "7200");

// Any valid account works for a simulated read. It never signs or submits.
const readerAccount = StrKey.encodeEd25519PublicKey(Buffer.alloc(32));

function server(url: string): rpc.Server {
  return new rpc.Server(url, { allowHttp: url.startsWith("http://") });
}

async function read(fn: string): Promise<unknown> {
  return retryRpc(rpcUrls(rpcUrl), async (url) => {
    const tx = new TransactionBuilder(new Account(readerAccount, "0"), {
      fee: "100",
      networkPassphrase: passphrase,
    })
      .addOperation(new Contract(contractId).call(fn))
      .setTimeout(30)
      .build();
    const sim = await server(url).simulateTransaction(tx);
    if (!rpc.Api.isSimulationSuccess(sim) || !sim.result) {
      throw new Error(`${fn} could not be read`);
    }
    return scValToNative(sim.result.retval);
  });
}

/** Optional reads stay null when an older deployment does not have the function. */
async function tryRead(fn: string): Promise<unknown> {
  try {
    return await read(fn);
  } catch {
    return null;
  }
}

function units(raw: unknown): string | null {
  if (typeof raw !== "bigint" && typeof raw !== "number") return null;
  const value = BigInt(raw);
  const abs = value < 0n ? -value : value;
  const scale = 10n ** BigInt(decimals);
  const fraction = (abs % scale).toString().padStart(decimals, "0").replace(/0+$/, "");
  return `${value < 0n ? "-" : ""}${abs / scale}${fraction ? `.${fraction}` : ""}`;
}

function text(raw: unknown): string | null {
  return typeof raw === "bigint" || typeof raw === "number" ? String(raw) : null;
}

function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

interface Stats {
  generatedAt: string;
  network: string;
  contractId: string;
  ledger: number;
  tvl: string | null;
  rewardRateBps: string | null;
  projectedRunwayLedgers: string | null;
  mode: "normal" | "paused" | "insolvency" | "unknown";
  solvency: { tokenBalance: string | null; totalPrincipal: string | null; surplusOrDeficit: string | null } | null;
  decimals: number;
  staleAfterSeconds: number;
}

async function collect(): Promise<Stats> {
  const state = (await read("vault_state")) as unknown[];
  const latest = await retryRpc(rpcUrls(rpcUrl), (url) => server(url).getLatestLedger());
  const [rate, runway, report, insolvent, paused] = await Promise.all([
    tryRead("get_reward_rate_bps"),
    tryRead("get_projected_runway"),
    tryRead("get_solvency_report"),
    tryRead("get_insolvency_mode"),
    tryRead("is_paused"),
  ]);
  const fields = report && typeof report === "object" ? (report as Record<string, unknown>) : null;
  return {
    generatedAt: new Date().toISOString(),
    network: passphrase,
    contractId,
    ledger: latest.sequence,
    tvl: units(state[1]),
    rewardRateBps: text(rate),
    projectedRunwayLedgers: text(runway),
    mode: insolvent === true ? "insolvency" : paused === true ? "paused" : paused === false ? "normal" : "unknown",
    solvency: fields
      ? {
          tokenBalance: units(fields.token_balance),
          totalPrincipal: units(fields.total_principal),
          surplusOrDeficit: units(fields.surplus_or_deficit),
        }
      : null,
    decimals,
    staleAfterSeconds,
  };
}

function render(stats: Stats): string {
  const cell = (value: string | null) => escapeHtml(value ?? "n/a");
  const rows: Array<[string, string | null]> = [
    ["Total value locked", stats.tvl],
    ["Reward rate (bps)", stats.rewardRateBps],
    ["Projected runway (ledgers)", stats.projectedRunwayLedgers],
    ["Mode", stats.mode],
    ["Token balance", stats.solvency?.tokenBalance ?? null],
    ["Staked principal", stats.solvency?.totalPrincipal ?? null],
    ["Surplus or deficit", stats.solvency?.surplusOrDeficit ?? null],
  ];
  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'" />
    <title>Vault status</title>
    <style>
      body { font-family: system-ui, sans-serif; max-width: 40rem; margin: 2rem auto; padding: 0 1rem; }
      table { border-collapse: collapse; width: 100%; }
      th, td { text-align: left; padding: 0.4rem 0.6rem; border-bottom: 1px solid #ccc; }
      #stale { background: #fff3cd; border: 1px solid #b58900; padding: 0.6rem; }
      code { overflow-wrap: anywhere; }
    </style>
  </head>
  <body>
    <main>
      <h1>Vault status</h1>
      <p id="stale" role="alert" hidden>This data is out of date. The page has not been refreshed recently.</p>
      <table>
        <tbody>
${rows.map(([name, value]) => `          <tr><th scope="row">${escapeHtml(name)}</th><td>${cell(value)}</td></tr>`).join("\n")}
        </tbody>
      </table>
      <p>Data from ledger ${stats.ledger}, read at <time id="generated" datetime="${escapeHtml(stats.generatedAt)}">${escapeHtml(stats.generatedAt)}</time>.</p>
      <p>Contract <code>${escapeHtml(stats.contractId)}</code></p>
      <p><a href="stats.json">stats.json</a></p>
    </main>
    <script>
      var age = (Date.now() - Date.parse(document.getElementById("generated").dateTime)) / 1000;
      if (age > ${stats.staleAfterSeconds}) document.getElementById("stale").hidden = false;
    </script>
  </body>
</html>
`;
}

async function main(): Promise<void> {
  if (!StrKey.isValidContract(contractId)) {
    console.error("Error: set CONTRACT_ID to the deployed vault contract id.");
    process.exitCode = 2;
    return;
  }
  const stats = await collect();
  await mkdir(outDir, { recursive: true });
  await writeFile(join(outDir, "stats.json"), JSON.stringify(stats, null, 2) + "\n");
  await writeFile(join(outDir, "index.html"), render(stats));
  console.log(`Wrote ${join(outDir, "index.html")} and ${join(outDir, "stats.json")} (ledger ${stats.ledger}).`);
}

main().catch((error: unknown) => {
  console.error(`Could not build the stats page: ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 2;
});
