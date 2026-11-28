//! Strict parsing of numbers that arrive from JavaScript as `f64`s or strings.

use polymesh_dart::Balance;

use crate::{WasmError, WasmResult};

/// `Number.MAX_SAFE_INTEGER`, 2^53 - 1.
pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// Accounts are hardened BIP-32 indices, so they must be below 2^31.
pub const ACCOUNT_LIMIT: u32 = 1 << 31;

/// A balance from a JavaScript number: a non-negative integer no greater than
/// `Number.MAX_SAFE_INTEGER`.
pub fn balance_from_f64(n: f64) -> WasmResult<Balance> {
    // NaN fails both comparisons; infinities fail the range check.
    if (0.0..=MAX_SAFE_INTEGER).contains(&n) && n.fract() == 0.0 {
        Ok(n as Balance)
    } else {
        Err(WasmError::invalid_input(
            "Balance number must be a non-negative integer no greater than \
             Number.MAX_SAFE_INTEGER. Use a BigInt for larger values",
        ))
    }
}

/// A balance from the decimal text of a JavaScript `BigInt`.
pub fn balance_from_bigint_decimal(s: &str) -> WasmResult<Balance> {
    s.parse::<Balance>()
        .map_err(|e| WasmError::invalid_input(format!("BigInt out of range for u64: {}", e)))
}

/// A balance from a string: decimal digits, or `0x`/`0X` and hex digits, with surrounding
/// whitespace ignored.
pub fn balance_from_str(s: &str) -> WasmResult<Balance> {
    let s = s.trim();
    // `from_str_radix` and `parse` also accept a leading `+`; a balance is digits only.
    const INVALID_DIGIT: &str = "invalid digit found in string";
    if let Some(digits) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        if digits.starts_with('+') {
            return Err(WasmError::invalid_input(format!(
                "Invalid hex balance: {}",
                INVALID_DIGIT
            )));
        }
        return Balance::from_str_radix(digits, 16)
            .map_err(|e| WasmError::invalid_input(format!("Invalid hex balance: {}", e)));
    }
    if s.starts_with('+') {
        return Err(WasmError::invalid_input(format!(
            "Invalid decimal balance: {}",
            INVALID_DIGIT
        )));
    }
    s.parse::<Balance>()
        .map_err(|e| WasmError::invalid_input(format!("Invalid decimal balance: {}", e)))
}

/// An account index: an integer from 0 to 2^31 - 1.
pub fn account_index_from_f64(n: f64) -> WasmResult<u32> {
    if (0.0..f64::from(ACCOUNT_LIMIT)).contains(&n) && n.fract() == 0.0 {
        Ok(n as u32)
    } else {
        Err(WasmError::invalid_input(format!(
            "Account index must be an integer from 0 to 2^31 - 1, not {}",
            n
        )))
    }
}

/// A BIP-39 mnemonic word count: 12, 15, 18, 21 or 24.
pub fn mnemonic_words_from_f64(n: f64) -> WasmResult<u32> {
    match [12, 15, 18, 21, 24]
        .into_iter()
        .find(|&w| f64::from(w) == n)
    {
        Some(words) => Ok(words),
        None => Err(WasmError::invalid_input(format!(
            "Mnemonic word count must be 12, 15, 18, 21 or 24, not {}",
            n
        ))),
    }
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
        assert_eq!(balance_from_f64(0.0), Ok(0));
        assert_eq!(balance_from_f64(-0.0), Ok(0));
        assert_eq!(balance_from_f64(1000.0), Ok(1000));
        assert_eq!(balance_from_f64(MAX_SAFE_INTEGER), Ok((1 << 53) - 1));
        for bad in [
            -1.0,
            1.5,
            MAX_SAFE_INTEGER + 1.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert_eq!(
                invalid(balance_from_f64(bad)),
                "Balance number must be a non-negative integer no greater than \
                 Number.MAX_SAFE_INTEGER. Use a BigInt for larger values"
            );
        }
    }

    #[test]
    fn balance_bigints_fit_u64() {
        assert_eq!(balance_from_bigint_decimal("0"), Ok(0));
        assert_eq!(
            balance_from_bigint_decimal("18446744073709551615"),
            Ok(u64::MAX)
        );
        for bad in ["18446744073709551616", "-1"] {
            assert!(invalid(balance_from_bigint_decimal(bad))
                .starts_with("BigInt out of range for u64: "));
        }
    }

    #[test]
    fn balance_strings_are_decimal_or_hex() {
        assert_eq!(balance_from_str(" 12 "), Ok(12));
        assert_eq!(balance_from_str("0x3e8"), Ok(1000));
        assert_eq!(balance_from_str("0X3E8"), Ok(1000));
        assert_eq!(balance_from_str("18446744073709551615"), Ok(u64::MAX));
        assert_eq!(balance_from_str("0xffffffffffffffff"), Ok(u64::MAX));
        for bad in [
            "",
            "  ",
            "-1",
            "+1",
            "1.5",
            "1e3",
            "12a",
            "18446744073709551616",
        ] {
            assert!(
                invalid(balance_from_str(bad)).starts_with("Invalid decimal balance: "),
                "{:?}",
                bad
            );
        }
        for bad in ["0x", "0x+1", "0x-1", "0xg", "0x10000000000000000"] {
            assert!(
                invalid(balance_from_str(bad)).starts_with("Invalid hex balance: "),
                "{:?}",
                bad
            );
        }
    }

    #[test]
    fn account_indices_are_hardened_integers() {
        assert_eq!(account_index_from_f64(0.0), Ok(0));
        assert_eq!(
            account_index_from_f64(2_147_483_647.0),
            Ok(ACCOUNT_LIMIT - 1)
        );
        for bad in [-1.0, 24.7, 2_147_483_648.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                invalid(account_index_from_f64(bad)),
                format!(
                    "Account index must be an integer from 0 to 2^31 - 1, not {}",
                    bad
                )
            );
        }
    }

    #[test]
    fn mnemonic_word_counts_are_bip39() {
        for words in [12, 15, 18, 21, 24] {
            assert_eq!(mnemonic_words_from_f64(words as f64), Ok(words));
        }
        for bad in [0.0, 13.0, 24.7, -12.0, 4_294_967_308.0, f64::NAN] {
            assert_eq!(
                invalid(mnemonic_words_from_f64(bad)),
                format!(
                    "Mnemonic word count must be 12, 15, 18, 21 or 24, not {}",
                    bad
                )
            );
        }
    }
}
