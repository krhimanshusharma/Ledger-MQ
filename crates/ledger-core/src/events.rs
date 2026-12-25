use serde::{Deserialize, Serialize};

/// Lifecycle status of a governed milestone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MilestoneStatus {
    /// Units have been reserved from the pool and assigned to the milestone.
    Allocated,
    /// At least one SHA-256 hashed evidence artifact has been attached.
    EvidenceSubmitted,
    /// Evidence has been verified and executive sign-off recorded.
    Approved,
    /// Milestone was cancelled and its remaining allocated units returned to reserve.
    Cancelled,
}

/// Domain payload variants recorded in the append-only governance audit log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LedgerEventKind {
    /// Genesis event establishing the ledger identity and initial reserve pool.
    LedgerInitialized {
        ledger_id: String,
        initial_reserve_units: u64,
        currency_label: String,
    },
    /// Adds newly authorized units into the unallocated reserve pool.
    ReserveAdded { amount_units: u64, reason: String },
    /// Allocates units from reserve to a new milestone.
    MilestoneAllocated {
        milestone_id: String,
        title: String,
        sector: String,
        owner: String,
        allocated_units: u64,
        expected_evidence_hash: Option<String>,
    },
    /// Attaches a SHA-256 fingerprinted artifact to an active milestone.
    EvidenceAttached {
        milestone_id: String,
        evidence_id: String,
        artifact_uri: String,
        sha256_hash: String,
        description: String,
    },
    /// Reallocates units from one active milestone to another with a mandatory reason.
    UnitsReallocated {
        from_milestone_id: String,
        to_milestone_id: String,
        amount_units: u64,
        reason: String,
    },
    /// Cancels an active milestone and returns its remaining units to the reserve pool.
    MilestoneCancelled {
        milestone_id: String,
        returned_units: u64,
        reason: String,
    },
    /// Records evidence-gated executive approval for a milestone.
    MilestoneApproved {
        milestone_id: String,
        evidence_hash: String,
        note: String,
    },
}

/// Immutable, hash-chained entry in the governance audit log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEvent {
    /// Strictly contiguous 1-based sequence number.
    pub seq: u64,
    /// Event timestamp in Unix epoch milliseconds (caller-provided for determinism).
    pub timestamp_ms: u64,
    /// Identifier of the actor (founder, approver, or contributor) issuing the command.
    pub actor: String,
    /// Lowercase SHA-256 hex digest of the preceding event (`GENESIS_PREV_HASH` for seq 1).
    pub prev_hash: String,
    /// Typed governance command payload.
    pub kind: LedgerEventKind,
    /// Lowercase SHA-256 hex digest computed over `{ seq, timestamp_ms, actor, prev_hash, kind }`.
    pub hash: String,
}
