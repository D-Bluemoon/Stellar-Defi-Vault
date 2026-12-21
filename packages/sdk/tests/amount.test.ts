import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  DEFAULT_SHARE_DECIMALS,
  amountToShares,
  formatAmount,
  parseAmount,
  scaleAmount,
  sharesToAmount,
} from "../src/amount.js";
import { describeVaultError } from "../src/errors.js";

interface ParityVectors {
  constants: {
    default_token_decimals: number;
  };
  amount_formatting: Array<{ raw: string; decimals: number; display: string }>;
  amount_parsing: Array<{ display: string; decimals: number; raw: string }>;
  amount_scaling: Array<{
    amount: string;
    from_decimals: number;
    to_decimals: number;
    expected: string;
  }>;
  share_conversions: Array<{
    total_shares: string;
    total_deposited: string;
    amount: string;
    token_decimals: number;
    expected_shares: string;
  }>;
  shares_to_amount_conversions: Array<{
    total_shares: string;
    total_deposited: string;
    shares: string;
    token_decimals: number;
    expected_amount: string;
  }>;
}

const vectors = JSON.parse(
  readFileSync(new URL("../../../test-data/parity_vectors.json", import.meta.url), "utf8"),
) as ParityVectors;

describe("SDK amount helpers parity with contract vectors", () => {
  it("matches default share decimals constant", () => {
    expect(DEFAULT_SHARE_DECIMALS).toBe(vectors.constants.default_token_decimals);
  });

  it("formats raw integers without floating-point rounding", () => {
    for (const item of vectors.amount_formatting) {
      expect(formatAmount(BigInt(item.raw), item.decimals)).toBe(item.display);
    }
  });

  it("parses decimal display strings into exact BigInt raw units", () => {
    for (const item of vectors.amount_parsing) {
      expect(parseAmount(item.display, item.decimals)).toBe(BigInt(item.raw));
    }
  });

  it("scales amounts across token decimals matching contract truncation", () => {
    for (const item of vectors.amount_scaling) {
      expect(scaleAmount(BigInt(item.amount), item.from_decimals, item.to_decimals)).toBe(
        BigInt(item.expected),
      );
    }
  });

  it("computes shares and underlying amounts matching contract share math", () => {
    for (const item of vectors.share_conversions) {
      const shares = amountToShares(
        BigInt(item.total_shares),
        BigInt(item.total_deposited),
        BigInt(item.amount),
        item.token_decimals,
      );
      expect(shares).toBe(BigInt(item.expected_shares));
    }

    for (const item of vectors.shares_to_amount_conversions) {
      const amt = sharesToAmount(
        BigInt(item.total_shares),
        BigInt(item.total_deposited),
        BigInt(item.shares),
        item.token_decimals,
      );
      expect(amt).toBe(BigInt(item.expected_amount));
    }
  });

  it("rejects out-of-range decimals and excess fractional precision", () => {
    expect(() => formatAmount(100n, -1)).toThrow(RangeError);
    expect(() => formatAmount(100n, 256)).toThrow(RangeError);
    expect(() => parseAmount("1.234", 2)).toThrow(RangeError);
    expect(() => parseAmount("abc", 7)).toThrow(RangeError);
  });

  it("describes legacy and domain vault error codes", () => {
    expect(describeVaultError(4)).toBe("Zero Amount");
    expect(describeVaultError(203)).toBe("Arithmetic or conversion error (203)");
    expect(describeVaultError(999)).toBe("Unknown vault error (999)");
  });
});
