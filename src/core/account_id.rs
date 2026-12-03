//! Chain account IDs given as SS58 addresses.

use blake2::{Blake2b512, Digest};

use crate::{WasmError, WasmResult};

/// What an SS58 checksum hashes before the address's prefix and account ID.
const CHECKSUM_CONTEXT: &[u8] = b"SS58PRE";

/// The checksum length of an SS58 address of a 32-byte account ID.
const CHECKSUM_LEN: usize = 2;

/// The 32-byte account ID that the SS58 address `s` encodes. The address is the base58 of a
/// network prefix (one byte below 64, or two bytes whose first is 64 to 127), the account ID, and
/// the first two bytes of the Blake2b-512 hash of `SS58PRE`, the prefix and the account ID.
/// Anything else, including an address of a key that isn't 32 bytes, is `InvalidInput`.
///
/// Any network prefix is accepted: the chain binds a proof to the account ID's bytes, which are the
/// same on every network.
///
/// NOTE: decoded here, not with `sp-core`'s `Ss58Codec`, which only the `polymesh-client` build
/// has (through polymesh-api); the published package is built without it.
pub fn account_id_from_ss58(s: &str) -> WasmResult<[u8; 32]> {
    let invalid =
        |cause: &str| WasmError::invalid_input(format!("Invalid SS58 address: {}", cause));
    let data = bs58::decode(s)
        .into_vec()
        .map_err(|e| invalid(&e.to_string()))?;
    let prefix_len = match data.first() {
        Some(0..=63) => 1,
        Some(64..=127) => 2,
        _ => return Err(invalid("unknown address format")),
    };
    // `saturating_sub` keeps the split in bounds; a too-short address fails the length check.
    let (body, checksum) = data.split_at(data.len().saturating_sub(CHECKSUM_LEN));
    let account_id: [u8; 32] = body
        .get(prefix_len..)
        .and_then(|id| id.try_into().ok())
        .ok_or_else(|| invalid("not a 32-byte account ID"))?;
    let hash = Blake2b512::new()
        .chain_update(CHECKSUM_CONTEXT)
        .chain_update(body)
        .finalize();
    if hash.get(..CHECKSUM_LEN) != Some(checksum) {
        return Err(invalid("checksum mismatch"));
    }
    Ok(account_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;

    /// The `//Alice` development account's ID.
    const ALICE: [u8; 32] = [
        0xd4, 0x35, 0x93, 0xc7, 0x15, 0xfd, 0xd3, 0x1c, 0x61, 0x14, 0x1a, 0xbd, 0x04, 0xa9, 0x9f,
        0xd6, 0x82, 0x2c, 0x85, 0x58, 0x85, 0x4c, 0xcd, 0xe3, 0x9a, 0x56, 0x84, 0xe7, 0xa5, 0x6d,
        0xa2, 0x7d,
    ];

    #[test]
    fn decodes_an_account_id_of_any_network_prefix() {
        for address in [
            // Prefix 42, the generic Substrate one.
            "5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY",
            // Prefix 12, Polymesh mainnet.
            "2HFAAoz9ZGHnLL84ytDhVBXggYv4avQCiS5ajtKLudRhUFrh",
            // Prefix 4242, a two-byte prefix.
            "mHpNjVNAj3mWbGmzwFqAt3Et9CLcYrpuYZbJ7um8uJY2uJ7E4",
        ] {
            assert_eq!(account_id_from_ss58(address), Ok(ALICE), "{}", address);
        }
    }

    #[test]
    fn rejects_anything_but_an_account_id_address() {
        for bad in [
            "",
            // Not base58: `0`, `O`, `I` and `l` aren't in its alphabet.
            "0GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY",
            // Alice's prefix-42 address with its last checksum characters changed.
            "5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutL8",
            // A 33-byte key (an ECDSA public key) under prefix 42.
            "KW7itot55zZFQ4soCM2AqjCLMCq2k9cFLzD1ya4jcetmcd4f5",
            // Alice's account ID under a first byte of 128, which no prefix encodes to.
            "DrZg9tnv91k6T93t3eGTHiNyeqWAxBSabYLp7AvGcpQG7iU3",
            "5",
        ] {
            let e = account_id_from_ss58(bad).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput, "{}: {}", bad, e);
        }
    }
}
