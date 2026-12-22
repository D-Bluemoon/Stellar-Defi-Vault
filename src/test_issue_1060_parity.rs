use serde_json::Value;

use crate::balance::{
    amount_to_shares_with_decimals, shares_to_amount_with_decimals, DEFAULT_TOKEN_DECIMALS,
};
use crate::constants::{
    BPS_DENOMINATOR, LEDGERS_PER_DAY, LEDGERS_PER_WEEK, STELLAR_LEDGERS_PER_YEAR,
};

const PARITY_VECTORS_JSON: &str = include_str!("../test-data/parity_vectors.json");

fn load_vectors() -> Value {
    serde_json::from_str(PARITY_VECTORS_JSON).expect("valid parity_vectors.json")
}

fn format_amount_i128(amount: i128, decimals: u32) -> String {
    assert!(decimals <= 255, "decimals out of range");
    let negative = amount < 0;
    let mag_str = amount.unsigned_abs().to_string();
    if decimals == 0 {
        return if negative {
            format!("-{mag_str}")
        } else {
            mag_str
        };
    }
    let dec = decimals as usize;
    let padded = if mag_str.len() <= dec {
        format!("{}{}", "0".repeat(dec + 1 - mag_str.len()), mag_str)
    } else {
        mag_str
    };
    let split = padded.len() - dec;
    let (whole, frac) = padded.split_at(split);
    if negative {
        format!("-{whole}.{frac}")
    } else {
        format!("{whole}.{frac}")
    }
}

fn parse_amount_i128(display: &str, decimals: u32) -> i128 {
    let trimmed = display.trim();
    let (negative, rest) = match trimmed.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, trimmed),
    };
    let (whole, frac) = match rest.split_once('.') {
        Some((w, f)) => (w, f),
        None => (rest, ""),
    };
    assert!(
        frac.len() <= decimals as usize,
        "too many fractional digits in {display}"
    );
    let mut digits = String::with_capacity(whole.len() + decimals as usize);
    digits.push_str(whole);
    digits.push_str(frac);
    for _ in frac.len()..(decimals as usize) {
        digits.push('0');
    }
    let mag: u128 = digits.parse().expect("valid unsigned integer magnitude");
    if negative && mag != 0 {
        if mag == (i128::MAX as u128) + 1 {
            i128::MIN
        } else {
            -(mag as i128)
        }
    } else {
        mag as i128
    }
}

fn div_round_half_up_u128(numerator: u128, denominator: u128) -> u128 {
    (numerator + denominator / 2) / denominator
}

fn days_str_to_ledgers_u128(days: &str) -> u128 {
    let (whole, frac) = match days.trim().split_once('.') {
        Some((w, f)) => (w, f),
        None => (days.trim(), ""),
    };
    let mut combined = String::with_capacity(whole.len() + frac.len());
    combined.push_str(whole);
    combined.push_str(frac);
    let numerator: u128 = combined.parse().expect("valid non-negative decimal days");
    let scale = 10_u128.pow(frac.len() as u32);
    div_round_half_up_u128(numerator * u128::from(LEDGERS_PER_DAY), scale)
}

fn days_str_to_ledgers_padded_u128(days: &str, pad_bps: u128) -> u128 {
    let base = days_str_to_ledgers_u128(days);
    let denom = BPS_DENOMINATOR as u128;
    div_round_half_up_u128(base * (denom + pad_bps), denom)
}

fn ledgers_to_days_parts_u128(ledgers: u128) -> (u128, u128, String) {
    let per_day = u128::from(LEDGERS_PER_DAY);
    let whole_days = ledgers / per_day;
    let remainder = ledgers % per_day;
    let scaled_1e6 = (ledgers * 1_000_000) / per_day;
    let whole_1e6 = scaled_1e6 / 1_000_000;
    let frac_1e6 = scaled_1e6 % 1_000_000;
    (whole_days, remainder, format!("{whole_1e6}.{frac_1e6:06}"))
}

#[test]
fn parity_constants_match_contract() {
    let vectors = load_vectors();
    let constants = &vectors["constants"];
    assert_eq!(
        constants["default_token_decimals"].as_u64(),
        Some(u64::from(DEFAULT_TOKEN_DECIMALS))
    );
    assert_eq!(
        constants["bps_denominator"].as_i64(),
        Some(BPS_DENOMINATOR as i64)
    );
    assert_eq!(
        constants["ledgers_per_day"].as_u64(),
        Some(u64::from(LEDGERS_PER_DAY))
    );
    assert_eq!(
        constants["ledgers_per_week"].as_u64(),
        Some(u64::from(LEDGERS_PER_WEEK))
    );
    assert_eq!(
        constants["stellar_ledgers_per_year"].as_u64(),
        Some(u64::from(STELLAR_LEDGERS_PER_YEAR))
    );
}

#[test]
fn parity_amount_formatting_and_parsing_vectors() {
    let vectors = load_vectors();
    for case in vectors["amount_formatting"]
        .as_array()
        .expect("amount_formatting array")
    {
        let raw: i128 = case["raw"].as_str().expect("raw").parse().expect("i128");
        let decimals = case["decimals"].as_u64().expect("decimals") as u32;
        let expected = case["display"].as_str().expect("display");
        assert_eq!(format_amount_i128(raw, decimals), expected);
    }

    for case in vectors["amount_parsing"]
        .as_array()
        .expect("amount_parsing array")
    {
        let display = case["display"].as_str().expect("display");
        let decimals = case["decimals"].as_u64().expect("decimals") as u32;
        let expected: i128 = case["raw"].as_str().expect("raw").parse().expect("i128");
        assert_eq!(parse_amount_i128(display, decimals), expected);
    }
}

#[test]
fn parity_amount_scaling_and_share_conversion_vectors() {
    let vectors = load_vectors();
    for case in vectors["amount_scaling"]
        .as_array()
        .expect("amount_scaling array")
    {
        let amt: i128 = case["amount"].as_str().expect("amount").parse().expect("i128");
        let from_dec = case["from_decimals"].as_u64().expect("from_decimals") as u32;
        let to_dec = case["to_decimals"].as_u64().expect("to_decimals") as u32;
        let exp: i128 = case["expected"].as_str().expect("exp").parse().expect("i128");
        if to_dec == DEFAULT_TOKEN_DECIMALS {
            let got = amount_to_shares_with_decimals(0, 0, amt, from_dec);
            assert_eq!(got, Some(exp));
        }
    }

    for case in vectors["share_conversions"]
        .as_array()
        .expect("share_conversions array")
    {
        let shares: i128 = case["total_shares"].as_str().expect("s").parse().expect("i128");
        let deposited: i128 = case["total_deposited"].as_str().expect("d").parse().expect("i128");
        let amt: i128 = case["amount"].as_str().expect("amt").parse().expect("i128");
        let dec = case["token_decimals"].as_u64().expect("dec") as u32;
        let exp: i128 = case["expected_shares"].as_str().expect("exp").parse().expect("i128");
        let got = amount_to_shares_with_decimals(shares, deposited, amt, dec);
        assert_eq!(got, Some(exp));
    }

    for case in vectors["shares_to_amount_conversions"]
        .as_array()
        .expect("shares_to_amount_conversions array")
    {
        let total_shares: i128 = case["total_shares"].as_str().expect("ts").parse().expect("i128");
        let deposited: i128 = case["total_deposited"].as_str().expect("td").parse().expect("i128");
        let shares: i128 = case["shares"].as_str().expect("sh").parse().expect("i128");
        let dec = case["token_decimals"].as_u64().expect("dec") as u32;
        let exp: i128 = case["expected_amount"].as_str().expect("exp").parse().expect("i128");
        let got = shares_to_amount_with_decimals(total_shares, deposited, shares, dec);
        assert_eq!(got, Some(exp));
    }
}

#[test]
fn parity_ledger_conversion_vectors() {
    let vectors = load_vectors();
    let ledger_vectors = &vectors["ledger_conversions"];

    for case in ledger_vectors["days_to_ledgers"]
        .as_array()
        .expect("days_to_ledgers array")
    {
        let days = case["days"].as_str().expect("days");
        let exp: u128 = case["expected"].as_str().expect("exp").parse().expect("u128");
        assert_eq!(days_str_to_ledgers_u128(days), exp);
    }

    for case in ledger_vectors["days_to_ledgers_padded"]
        .as_array()
        .expect("days_to_ledgers_padded array")
    {
        let days = case["days"].as_str().expect("days");
        let pad_bps = u128::from(case["pad_bps"].as_u64().expect("pad_bps"));
        let exp: u128 = case["expected"].as_str().expect("exp").parse().expect("u128");
        assert_eq!(days_str_to_ledgers_padded_u128(days, pad_bps), exp);
    }

    for case in ledger_vectors["ledgers_to_days"]
        .as_array()
        .expect("ledgers_to_days array")
    {
        let ledgers: u128 = case["ledgers"].as_str().expect("l").parse().expect("u128");
        let exp_whole: u128 = case["whole_days"].as_str().expect("w").parse().expect("u128");
        let exp_rem: u128 = case["remainder_ledgers"].as_str().expect("r").parse().expect("u128");
        let exp_1e6 = case["days_floor_1e6"].as_str().expect("days_floor_1e6");
        let (whole, rem, floor_1e6) = ledgers_to_days_parts_u128(ledgers);
        assert_eq!(whole, exp_whole);
        assert_eq!(rem, exp_rem);
        assert_eq!(floor_1e6, exp_1e6);
    }
}
