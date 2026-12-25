//! MenQor Ledger / Ops core governance engine.
//!
//! Provides an allocation-first, evidence-gated, event-sourced ledger with
//! deterministic state replay and SHA-256 hash-chain tamper detection.

pub mod audit;
pub mod engine;
pub mod events;

pub use audit::{
    compute_event_hash, compute_sha256_hex, is_valid_sha256_hex, normalize_sha256_hex,
    verify_chain, GENESIS_PREV_HASH,
};
pub use engine::{
    AllocateMilestoneInput, AllocationSummary, ApproveMilestoneInput, AttachEvidenceInput,
    EvidenceRecord, GovernanceLedger, LedgerError, MilestoneState, ReallocateUnitsInput,
};
pub use events::{AuditEvent, LedgerEventKind, MilestoneStatus};
