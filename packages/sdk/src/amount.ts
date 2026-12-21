/** Default Soroban/Stellar share precision (7 decimals). */
export const DEFAULT_SHARE_DECIMALS = 7;

function assertValidDecimals(decimals: number): void {
  if (!Number.isInteger(decimals) || decimals < 0 || decimals > 255) {
    throw new RangeError("Token decimals must be an integer from 0 through 255");
  }
}

/** Format a raw token amount in exact decimal notation without floating-point conversion. */
export function formatAmount(amount: bigint, decimals: number): string {
  assertValidDecimals(decimals);
  const magnitude = amount < 0n ? -amount : amount;
  const digits = magnitude.toString().padStart(decimals + 1, "0");
  const sign = amount < 0n ? "-" : "";
  if (decimals === 0) {
    return `${sign}${digits}`;
  }
  return `${sign}${digits.slice(0, -decimals)}.${digits.slice(-decimals)}`;
}

/**
 * Parse a decimal string into raw base-unit `bigint` without floating-point math.
 * Rejects malformed strings and fractional parts with more digits than `decimals`.
 */
export function parseAmount(display: string, decimals: number): bigint {
  assertValidDecimals(decimals);
  const trimmed = display.trim();
  const match = /^(-)?(\d+)(?:\.(\d+))?$/.exec(trimmed);
  if (!match) {
    throw new RangeError(`Invalid decimal amount: "${display}"`);
  }
  const negative = match[1] === "-";
  const whole = match[2] ?? "0";
  const frac = match[3] ?? "";
  if (frac.length > decimals) {
    throw new RangeError(`Amount "${display}" exceeds ${decimals} decimal places`);
  }
  const rawMagnitude = BigInt(whole + frac.padEnd(decimals, "0"));
  return negative && rawMagnitude !== 0n ? -rawMagnitude : rawMagnitude;
}

/**
 * Rescale an integer token amount between decimal precisions using exact BigInt arithmetic.
 * Mirrors `src/balance/shares.rs::scale_amount` (truncating toward zero when downscaling).
 */
export function scaleAmount(amount: bigint, fromDecimals: number, toDecimals: number): bigint {
  assertValidDecimals(fromDecimals);
  assertValidDecimals(toDecimals);
  if (fromDecimals === toDecimals) {
    return amount;
  }
  if (fromDecimals < toDecimals) {
    return amount * 10n ** BigInt(toDecimals - fromDecimals);
  }
  return amount / 10n ** BigInt(fromDecimals - toDecimals);
}

/**
 * Convert a deposit amount into vault shares using exact BigInt math.
 * Mirrors `src/balance/shares.rs::amount_to_shares_with_decimals`.
 */
export function amountToShares(
  totalShares: bigint,
  totalDeposited: bigint,
  amount: bigint,
  tokenDecimals: number = DEFAULT_SHARE_DECIMALS,
): bigint {
  if (totalShares === 0n || totalDeposited === 0n) {
    return scaleAmount(amount, tokenDecimals, DEFAULT_SHARE_DECIMALS);
  }
  return (amount * totalShares) / totalDeposited;
}

/**
 * Convert vault shares into underlying token base units using exact BigInt math.
 * Mirrors `src/balance/shares.rs::shares_to_amount_with_decimals`.
 */
export function sharesToAmount(
  totalShares: bigint,
  totalDeposited: bigint,
  shares: bigint,
  _tokenDecimals: number = DEFAULT_SHARE_DECIMALS,
): bigint {
  if (totalShares === 0n) {
    return 0n;
  }
  return (shares * totalDeposited) / totalShares;
}
