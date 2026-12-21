/**
 * Shared ledger-time conversion helpers.
 *
 * Stellar ledger close time is not fixed at five seconds; these helpers use the
 * protocol's single `LEDGERS_PER_DAY` constant (mirroring `src/constants.rs`)
 * so every TypeScript call site converts the same way. All results are
 * approximate wall-clock estimates — see `docs/TIME.md`.
 */

/** Mirrors `src/constants::LEDGERS_PER_DAY` (86_400s / 5s target close). */
export const LEDGERS_PER_DAY = 17_280;

/** Mirrors `src/constants::LEDGERS_PER_WEEK`. */
export const LEDGERS_PER_WEEK = LEDGERS_PER_DAY * 7;

/** Mirrors `src/constants::STELLAR_LEDGERS_PER_YEAR`. */
export const STELLAR_LEDGERS_PER_YEAR = LEDGERS_PER_DAY * 365;

/** Default padding (basis points) added by `daysToLedgersPadded` for calendar deadlines. */
export const DEFAULT_CALENDAR_PAD_BPS = 1_000; // 10%

/** BigInt variant of `LEDGERS_PER_DAY` for overflow-free ledger math. */
export const LEDGERS_PER_DAY_BIGINT = 17_280n;

/** BigInt variant of `LEDGERS_PER_WEEK`. */
export const LEDGERS_PER_WEEK_BIGINT = LEDGERS_PER_DAY_BIGINT * 7n;

/** BigInt variant of `STELLAR_LEDGERS_PER_YEAR`. */
export const STELLAR_LEDGERS_PER_YEAR_BIGINT = LEDGERS_PER_DAY_BIGINT * 365n;

/** Mirrors `src/constants::BPS_DENOMINATOR`. */
export const BPS_DENOMINATOR_BIGINT = 10_000n;

/** BigInt variant of `DEFAULT_CALENDAR_PAD_BPS`. */
export const DEFAULT_CALENDAR_PAD_BPS_BIGINT = 1_000n;

function parseDecimalToScaledBigInt(input: bigint | number | string): {
  numerator: bigint;
  scale: bigint;
} {
  if (typeof input === "bigint") {
    if (input < 0n) {
      throw new RangeError(`Expected non-negative value, got ${input}`);
    }
    return { numerator: input, scale: 1n };
  }
  const raw = typeof input === "number" ? String(input) : input.trim();
  if (typeof input === "number" && (!Number.isFinite(input) || input < 0)) {
    throw new RangeError(`Expected a finite number >= 0, got ${input}`);
  }
  const match = /^(\d+)(?:\.(\d+))?$/.exec(raw);
  if (!match) {
    throw new RangeError(`Expected a non-negative decimal value, got ${raw}`);
  }
  const whole = match[1] ?? "0";
  const frac = match[2] ?? "";
  return {
    numerator: BigInt(whole + frac),
    scale: 10n ** BigInt(frac.length),
  };
}

function divRoundHalfUp(numerator: bigint, denominator: bigint): bigint {
  return (numerator + denominator / 2n) / denominator;
}

/**
 * Convert a (possibly fractional) day count to ledgers using exact BigInt arithmetic
 * and half-up rounding to the nearest whole ledger.
 */
export function daysToLedgersBigInt(days: bigint | number | string): bigint {
  const { numerator, scale } = parseDecimalToScaledBigInt(days);
  return divRoundHalfUp(numerator * LEDGERS_PER_DAY_BIGINT, scale);
}

/**
 * Like `daysToLedgersBigInt`, adding `padBps` basis points for close-time variance
 * using exact BigInt arithmetic (`round_half_up(base * (10_000 + padBps) / 10_000)`).
 */
export function daysToLedgersPaddedBigInt(
  days: bigint | number | string,
  padBps: bigint | number = DEFAULT_CALENDAR_PAD_BPS_BIGINT,
): bigint {
  const pad = typeof padBps === "bigint" ? padBps : BigInt(padBps);
  if (typeof padBps === "number" && (!Number.isInteger(padBps) || padBps < 0)) {
    throw new RangeError(`padBps must be a non-negative integer, got ${padBps}`);
  }
  if (pad < 0n) {
    throw new RangeError(`padBps must be >= 0, got ${pad}`);
  }
  const base = daysToLedgersBigInt(days);
  return divRoundHalfUp(base * (BPS_DENOMINATOR_BIGINT + pad), BPS_DENOMINATOR_BIGINT);
}

/**
 * Convert a ledger count to whole days, remainder ledgers, and a 6-decimal floor
 * day string using exact BigInt arithmetic.
 */
export function ledgersToDaysParts(ledgers: bigint): {
  wholeDays: bigint;
  remainderLedgers: bigint;
  daysFloor1e6: string;
} {
  if (ledgers < 0n) {
    throw new RangeError(`ledgers must be >= 0, got ${ledgers}`);
  }
  const wholeDays = ledgers / LEDGERS_PER_DAY_BIGINT;
  const remainderLedgers = ledgers % LEDGERS_PER_DAY_BIGINT;
  const scaled1e6 = (ledgers * 1_000_000n) / LEDGERS_PER_DAY_BIGINT;
  const wholePart = scaled1e6 / 1_000_000n;
  const fracPart = (scaled1e6 % 1_000_000n).toString().padStart(6, "0");
  return {
    wholeDays,
    remainderLedgers,
    daysFloor1e6: `${wholePart}.${fracPart}`,
  };
}

/**
 * Convert a (possibly fractional) day count to ledgers at the 5s target.
 * Rounds to the nearest whole ledger using BigInt math. See `docs/TIME.md`.
 */
export function daysToLedgers(days: number): number {
  if (!Number.isFinite(days) || days < 0) {
    throw new RangeError(`days must be a finite number >= 0, got ${days}`);
  }
  return Number(daysToLedgersBigInt(days));
}

/**
 * Convert a ledger count to (fractional) days at the 5s target.
 * See `docs/TIME.md` — wall-clock duration is approximate.
 */
export function ledgersToDays(ledgers: number): number {
  if (!Number.isFinite(ledgers) || ledgers < 0) {
    throw new RangeError(`ledgers must be a finite number >= 0, got ${ledgers}`);
  }
  return ledgers / LEDGERS_PER_DAY;
}

/**
 * Like `daysToLedgers`, but pads for close-time variance when the result is
 * used as a calendar-facing deadline. `padBps` is in basis points (10_000 = 100%).
 */
export function daysToLedgersPadded(days: number, padBps: number = DEFAULT_CALENDAR_PAD_BPS): number {
  if (!Number.isFinite(padBps) || padBps < 0) {
    throw new RangeError(`padBps must be a finite number >= 0, got ${padBps}`);
  }
  const base = daysToLedgersBigInt(days);
  const { numerator, scale } = parseDecimalToScaledBigInt(padBps);
  const bpsScaled = BPS_DENOMINATOR_BIGINT * scale + numerator;
  return Number(divRoundHalfUp(base * bpsScaled, BPS_DENOMINATOR_BIGINT * scale));
}
