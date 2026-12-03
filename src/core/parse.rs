//! Strict parsing of numbers that arrive from JavaScript as `f64`s or strings.

use core::ops::RangeInclusive;

use polymesh_dart::Balance;

use crate::{WasmError, WasmResult};

/// `Number.MAX_SAFE_INTEGER`, 2^53 - 1.
pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// The account indices: hardened BIP-32 indices, so below 2^31.
pub const ACCOUNT_RANGE: RangeInclusive<u32> = 0..=(1 << 31) - 1;

/// The BIP-39 mnemonic word counts.
pub const MNEMONIC_WORDS: [u32; 5] = [12, 15, 18, 21, 24];

/// The `InvalidInput` error for a balance argument named `name` (its JavaScript name, such as
/// `amount`) whose value, shown as `shown`, isn't a `BalanceLike` at all: `Invalid amount:
/// expected a bigint, a number, or a decimal or 0x-hex string, not true`.
pub fn balance_error(name: &str, shown: &str) -> WasmError {
    WasmError::invalid_input(format!(
        "Invalid {}: expected a bigint, a number, or a decimal or 0x-hex string, not {}",
        name, shown
    ))
}

/// A balance argument named `name` given as a JavaScript number: a non-negative integer no
/// greater than `Number.MAX_SAFE_INTEGER`. Otherwise `InvalidInput` `Invalid amount: expected a
/// non-negative integer no greater than Number.MAX_SAFE_INTEGER (use a bigint for larger
/// values), not 1.5`.
pub fn balance_from_f64(n: f64, name: &str) -> WasmResult<Balance> {
    // NaN fails both comparisons; infinities fail the range check.
    if (0.0..=MAX_SAFE_INTEGER).contains(&n) && n.fract() == 0.0 {
        Ok(n as Balance)
    } else {
        Err(WasmError::invalid_input(format!(
            "Invalid {}: expected a non-negative integer no greater than \
             Number.MAX_SAFE_INTEGER (use a bigint for larger values), not {}",
            name, n
        )))
    }
}

/// A balance argument named `name` given as a string: decimal digits, or `0x`/`0X` and hex
/// digits, from 0 to 2^64 - 1, with surrounding whitespace ignored. Otherwise `InvalidInput`
/// `Invalid amount: expected a decimal or 0x-hex string of an integer from 0 to 2^64 - 1, not
/// "1.5"`.
pub fn balance_from_str(s: &str, name: &str) -> WasmResult<Balance> {
    let trimmed = s.trim();
    let (digits, radix) = match trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        Some(hex) => (hex, 16),
        None => (trimmed, 10),
    };
    // `from_str_radix` also accepts a leading `+`; a balance is digits only.
    let parsed = if digits.starts_with('+') {
        None
    } else {
        Balance::from_str_radix(digits, radix).ok()
    };
    parsed.ok_or_else(|| {
        WasmError::invalid_input(format!(
            "Invalid {}: expected a decimal or 0x-hex string of an integer from 0 to \
                 2^64 - 1, not {:?}",
            name, s
        ))
    })
}

/// An unsigned integer argument named `name` (its JavaScript name, such as `assetId`) given as
/// a JavaScript number: an integer in `range`. `-0` is 0; NaN, infinities, fractions and values
/// outside `range` are `InvalidInput`, [`uint_error`].
pub fn uint_from_f64(n: f64, name: &str, range: RangeInclusive<u32>) -> WasmResult<u32> {
    // NaN fails the range check; infinities fall outside it.
    if (f64::from(*range.start())..=f64::from(*range.end())).contains(&n) && n.fract() == 0.0 {
        Ok(n as u32)
    } else {
        Err(uint_error(name, range, &n.to_string()))
    }
}

/// The `InvalidInput` error for an unsigned integer argument named `name` whose value, shown as
/// `shown`, isn't an integer in `range`: `Invalid assetId: expected an integer from 0 to
/// 2^32 - 1, not "1"`. The bounds 2^32 - 1 and 2^31 - 1 are written as powers of two.
pub fn uint_error(name: &str, range: RangeInclusive<u32>, shown: &str) -> WasmError {
    WasmError::invalid_input(format!(
        "Invalid {}: expected an integer from {} to {}, not {}",
        name,
        bound(*range.start()),
        bound(*range.end()),
        shown
    ))
}

/// `n` as an error message shows a range's bound.
fn bound(n: u32) -> String {
    match n {
        u32::MAX => "2^32 - 1".to_string(),
        0x7fff_ffff => "2^31 - 1".to_string(),
        n => n.to_string(),
    }
}

/// An integer argument named `name` given as a JavaScript number that must be one of `allowed`
/// (such as a mnemonic word count). Otherwise `InvalidInput`, [`one_of_error`].
pub fn one_of_from_f64(n: f64, name: &str, allowed: &[u32]) -> WasmResult<u32> {
    allowed
        .iter()
        .copied()
        .find(|&a| f64::from(a) == n)
        .ok_or_else(|| one_of_error(name, allowed, &n.to_string()))
}

/// The `InvalidInput` error for an integer argument named `name` whose value, shown as `shown`,
/// isn't one of `allowed`: `Invalid words: expected 12, 15, 18, 21 or 24, not 13`.
pub fn one_of_error(name: &str, allowed: &[u32], shown: &str) -> WasmError {
    let list = match allowed {
        [] => String::new(),
        [only] => only.to_string(),
        [init @ .., last] => format!(
            "{} or {}",
            init.iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            last
        ),
    };
    WasmError::invalid_input(format!(
        "Invalid {}: expected {}, not {}",
        name, list, shown
    ))
}

/// The `InvalidInput` error for a `u64` argument named `name` (its JavaScript name, such as
/// `leafIndex`) whose value, shown as `shown`, isn't a `bigint` from 0 to 2^64 - 1: `Invalid
/// leafIndex: expected a bigint from 0 to 2^64 - 1, not -1n`.
pub fn u64_error(name: &str, shown: &str) -> WasmError {
    WasmError::invalid_input(format!(
        "Invalid {}: expected a bigint from 0 to 2^64 - 1, not {}",
        name, shown
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;

    fn invalid<T: core::fmt::Debug>(r: WasmResult<T>) -> String {
        let e = r.unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput, "{}", e);
        e.message
    }

    #[test]
    fn balance_numbers_are_safe_non_negative_integers() {
        assert_eq!(balance_from_f64(0.0, "amount"), Ok(0));
        assert_eq!(balance_from_f64(-0.0, "amount"), Ok(0));
        assert_eq!(balance_from_f64(1000.0, "amount"), Ok(1000));
        assert_eq!(
            balance_from_f64(MAX_SAFE_INTEGER, "amount"),
            Ok((1 << 53) - 1)
        );
        for bad in [
            -1.0,
            1.5,
            MAX_SAFE_INTEGER + 1.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert_eq!(
                invalid(balance_from_f64(bad, "maxAmount")),
                format!(
                    "Invalid maxAmount: expected a non-negative integer no greater than \
                     Number.MAX_SAFE_INTEGER (use a bigint for larger values), not {}",
                    bad
                )
            );
        }
    }

    #[test]
    fn balance_strings_are_decimal_or_hex() {
        assert_eq!(balance_from_str(" 12 ", "amount"), Ok(12));
        assert_eq!(balance_from_str("0x3e8", "amount"), Ok(1000));
        assert_eq!(balance_from_str("0X3E8", "amount"), Ok(1000));
        assert_eq!(
            balance_from_str("18446744073709551615", "amount"),
            Ok(u64::MAX)
        );
        assert_eq!(
            balance_from_str("0xffffffffffffffff", "amount"),
            Ok(u64::MAX)
        );
        for bad in [
            "",
            "  ",
            "-1",
            "-0",
            "+1",
            "1.5",
            "1e3",
            "12a",
            "18446744073709551616",
            "0x",
            "0x+1",
            "0x-1",
            "0xg",
            "0x0x1",
            "0x10000000000000000",
            "0b101",
            "0o7",
        ] {
            assert_eq!(
                invalid(balance_from_str(bad, "amount")),
                format!(
                    "Invalid amount: expected a decimal or 0x-hex string of an integer from 0 \
                     to 2^64 - 1, not {:?}",
                    bad
                )
            );
        }
    }

    #[test]
    fn balance_errors_name_the_argument() {
        assert_eq!(
            invalid::<()>(Err(balance_error("amount", "true"))),
            "Invalid amount: expected a bigint, a number, or a decimal or 0x-hex string, not true"
        );
    }

    #[test]
    fn account_indices_are_hardened_integers() {
        assert_eq!(uint_from_f64(0.0, "account", ACCOUNT_RANGE), Ok(0));
        assert_eq!(
            uint_from_f64(2_147_483_647.0, "account", ACCOUNT_RANGE),
            Ok((1 << 31) - 1)
        );
        for bad in [-1.0, 24.7, 2_147_483_648.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                invalid(uint_from_f64(bad, "account", ACCOUNT_RANGE)),
                format!(
                    "Invalid account: expected an integer from 0 to 2^31 - 1, not {}",
                    bad
                )
            );
        }
    }

    #[test]
    fn uints_respect_a_lower_bound() {
        assert_eq!(uint_from_f64(1.0, "count", 1..=256), Ok(1));
        assert_eq!(uint_from_f64(256.0, "count", 1..=256), Ok(256));
        for bad in [0.0, -0.0, 257.0] {
            assert_eq!(
                invalid(uint_from_f64(bad, "count", 1..=256)),
                format!(
                    "Invalid count: expected an integer from 1 to 256, not {}",
                    bad
                )
            );
        }
    }

    #[test]
    fn uints_are_integers_in_range() {
        assert_eq!(uint_from_f64(0.0, "legId", 0..=u32::MAX), Ok(0));
        assert_eq!(uint_from_f64(-0.0, "legId", 0..=u32::MAX), Ok(0));
        assert_eq!(uint_from_f64(7.0, "legId", 0..=u32::MAX), Ok(7));
        assert_eq!(
            uint_from_f64(f64::from(u32::MAX), "legId", 0..=u32::MAX),
            Ok(u32::MAX)
        );
        assert_eq!(uint_from_f64(255.0, "height", 0..=255), Ok(255));
        for bad in [
            -1.0,
            1.5,
            f64::from(u32::MAX) + 1.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert_eq!(
                invalid(uint_from_f64(bad, "legId", 0..=u32::MAX)),
                format!(
                    "Invalid legId: expected an integer from 0 to 2^32 - 1, not {}",
                    bad
                )
            );
        }
        assert_eq!(
            invalid(uint_from_f64(256.0, "height", 0..=255)),
            "Invalid height: expected an integer from 0 to 255, not 256"
        );
    }

    #[test]
    fn u64_errors_name_the_argument() {
        assert_eq!(
            invalid::<()>(Err(u64_error("leafIndex", "-1n"))),
            "Invalid leafIndex: expected a bigint from 0 to 2^64 - 1, not -1n"
        );
    }

    #[test]
    fn mnemonic_word_counts_are_bip39() {
        for words in MNEMONIC_WORDS {
            assert_eq!(
                one_of_from_f64(words as f64, "words", &MNEMONIC_WORDS),
                Ok(words)
            );
        }
        for bad in [0.0, 13.0, 24.7, -12.0, 4_294_967_308.0, f64::NAN] {
            assert_eq!(
                invalid(one_of_from_f64(bad, "words", &MNEMONIC_WORDS)),
                format!("Invalid words: expected 12, 15, 18, 21 or 24, not {}", bad)
            );
        }
        assert_eq!(
            invalid::<()>(Err(one_of_error("n", &[7], "8"))),
            "Invalid n: expected 7, not 8"
        );
    }
}
