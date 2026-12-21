import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  DEFAULT_CALENDAR_PAD_BPS,
  LEDGERS_PER_DAY,
  LEDGERS_PER_DAY_BIGINT,
  LEDGERS_PER_WEEK,
  STELLAR_LEDGERS_PER_YEAR,
  daysToLedgers,
  daysToLedgersBigInt,
  daysToLedgersPadded,
  daysToLedgersPaddedBigInt,
  ledgersToDays,
  ledgersToDaysParts,
} from "./time.js";

interface TimeParityVectors {
  constants: {
    ledgers_per_day: number;
    ledgers_per_week: number;
    stellar_ledgers_per_year: number;
    default_calendar_pad_bps: number;
  };
  ledger_conversions: {
    days_to_ledgers: Array<{ days: string; expected: string }>;
    days_to_ledgers_padded: Array<{ days: string; pad_bps: number; expected: string }>;
    ledgers_to_days: Array<{
      ledgers: string;
      whole_days: string;
      remainder_ledgers: string;
      days_floor_1e6: string;
    }>;
  };
}

const vectors = JSON.parse(
  readFileSync(new URL("../test-data/parity_vectors.json", import.meta.url), "utf8"),
) as TimeParityVectors;

describe("Time helper parity with contract constants and vectors", () => {
  it("matches contract ledger constants", () => {
    expect(LEDGERS_PER_DAY).toBe(vectors.constants.ledgers_per_day);
    expect(LEDGERS_PER_DAY_BIGINT).toBe(BigInt(vectors.constants.ledgers_per_day));
    expect(LEDGERS_PER_WEEK).toBe(vectors.constants.ledgers_per_week);
    expect(STELLAR_LEDGERS_PER_YEAR).toBe(vectors.constants.stellar_ledgers_per_year);
    expect(DEFAULT_CALENDAR_PAD_BPS).toBe(vectors.constants.default_calendar_pad_bps);
  });

  it("converts days to ledgers using exact BigInt rounding at edges", () => {
    for (const item of vectors.ledger_conversions.days_to_ledgers) {
      expect(daysToLedgersBigInt(item.days)).toBe(BigInt(item.expected));
      const numericDays = Number(item.days);
      if (Number.isSafeInteger(Number(item.expected))) {
        expect(daysToLedgers(numericDays)).toBe(Number(item.expected));
      }
    }
  });

  it("converts padded days to ledgers without floating-point bps drift", () => {
    for (const item of vectors.ledger_conversions.days_to_ledgers_padded) {
      expect(daysToLedgersPaddedBigInt(item.days, BigInt(item.pad_bps))).toBe(
        BigInt(item.expected),
      );
      if (Number.isSafeInteger(Number(item.expected))) {
        expect(daysToLedgersPadded(Number(item.days), item.pad_bps)).toBe(Number(item.expected));
      }
    }
  });

  it("splits ledgers into exact whole days, remainder ledgers, and 1e6 floor string", () => {
    for (const item of vectors.ledger_conversions.ledgers_to_days) {
      const parts = ledgersToDaysParts(BigInt(item.ledgers));
      expect(parts.wholeDays).toBe(BigInt(item.whole_days));
      expect(parts.remainderLedgers).toBe(BigInt(item.remainder_ledgers));
      expect(parts.daysFloor1e6).toBe(item.days_floor_1e6);
    }
    expect(ledgersToDays(LEDGERS_PER_DAY)).toBe(1);
    expect(ledgersToDays(0)).toBe(0);
  });

  it("rejects negative or non-finite inputs", () => {
    expect(() => daysToLedgers(-1)).toThrow(RangeError);
    expect(() => daysToLedgers(Number.NaN)).toThrow(RangeError);
    expect(() => daysToLedgersBigInt("-1")).toThrow(RangeError);
    expect(() => daysToLedgersPaddedBigInt("1", -1n)).toThrow(RangeError);
    expect(() => ledgersToDays(-1)).toThrow(RangeError);
    expect(() => ledgersToDaysParts(-1n)).toThrow(RangeError);
  });
});
