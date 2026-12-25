use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::engine::LedgerError;
use crate::events::{AuditEvent, LedgerEventKind};

/// Sentinel `prev_hash` value required for the genesis event (`seq == 1`).
pub const GENESIS_PREV_HASH: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

/// Expected character length of a hex-encoded SHA-256 digest.
const SHA256_HEX_LEN: usize = 64;

#[derive(Serialize)]
struct CanonicalEventPayload<'a> {
    seq: u64,
    timestamp_ms: u64,
    actor: &'a str,
    prev_hash: &'a str,
    kind: &'a LedgerEventKind,
}

/// Computes the lowercase hex-encoded SHA-256 digest of an arbitrary byte slice.
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Returns `true` if `value` is a valid 64-character hexadecimal SHA-256 digest.
pub fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == SHA256_HEX_LEN && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Validates and normalizes a SHA-256 hex digest to lowercase.
pub fn normalize_sha256_hex(value: &str) -> Result<String, LedgerError> {
    let trimmed = value.trim();
    if !is_valid_sha256_hex(trimmed) {
        return Err(LedgerError::InvalidHashFormat {
            hash: value.to_string(),
        });
    }
    Ok(trimmed.to_ascii_lowercase())
}

/// Computes the canonical SHA-256 hash for an [`AuditEvent`], excluding its `hash` field.
///
/// Field ordering is fixed by `CanonicalEventPayload` and all event variants avoid
/// unordered maps, ensuring deterministic digests across platforms.
pub fn compute_event_hash(event: &AuditEvent) -> Result<String, LedgerError> {
    let payload = CanonicalEventPayload {
        seq: event.seq,
        timestamp_ms: event.timestamp_ms,
        actor: &event.actor,
        prev_hash: &event.prev_hash,
        kind: &event.kind,
    };
    let canonical_bytes =
        serde_json::to_vec(&payload).map_err(|err| LedgerError::Serialization(err.to_string()))?;
    Ok(compute_sha256_hex(&canonical_bytes))
}

/// Verifies sequence continuity, `prev_hash` linkage, and SHA-256 digests for an audit chain.
///
/// An empty slice is treated as vacuously valid. For non-empty slices, events must start
/// at `seq == 1`, reference [`GENESIS_PREV_HASH`] on the first entry, increment `seq` by 1
/// without gaps, link each `prev_hash` to the prior event's `hash`, and match their
/// recomputed canonical SHA-256 hash exactly.
pub fn verify_chain(events: &[AuditEvent]) -> Result<(), LedgerError> {
    let mut expected_prev_hash = GENESIS_PREV_HASH;

    for (index, event) in events.iter().enumerate() {
        let expected_seq =
            (index as u64)
                .checked_add(1)
                .ok_or(LedgerError::ArithmeticOverflow {
                    context: "audit event sequence",
                })?;

        if event.seq != expected_seq {
            return Err(LedgerError::InvalidSequence {
                expected: expected_seq,
                actual: event.seq,
            });
        }

        if event.prev_hash != expected_prev_hash {
            return Err(LedgerError::BrokenChainLink {
                seq: event.seq,
                expected: expected_prev_hash.to_string(),
                actual: event.prev_hash.clone(),
            });
        }

        let expected_hash = compute_event_hash(event)?;
        if event.hash != expected_hash {
            return Err(LedgerError::TamperedEventHash {
                seq: event.seq,
                expected: expected_hash,
                actual: event.hash.clone(),
            });
        }

        expected_prev_hash = &event.hash;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_known_sha256_digest() {
        // Known FIPS 180-4 test vector for "abc".
        assert_eq!(
            compute_sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn normalizes_and_validates_sha256_hex() {
        let upper = "  BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD  ";
        assert_eq!(
            normalize_sha256_hex(upper).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(matches!(
            normalize_sha256_hex("deadbeef"),
            Err(LedgerError::InvalidHashFormat { .. })
        ));
        assert!(!is_valid_sha256_hex(&"g".repeat(64)));
    }

    #[test]
    fn empty_chain_is_valid() {
        assert!(verify_chain(&[]).is_ok());
    }
}
