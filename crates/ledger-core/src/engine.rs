use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::audit::{compute_event_hash, normalize_sha256_hex, verify_chain, GENESIS_PREV_HASH};
use crate::events::{AuditEvent, LedgerEventKind, MilestoneStatus};

/// Errors returned by governance commands, state replay, and chain verification.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LedgerError {
    #[error("required field `{field}` must not be empty")]
    EmptyField { field: &'static str },

    #[error("operation `{operation}` requires a positive unit amount")]
    ZeroAmount { operation: &'static str },

    #[error("milestone `{milestone_id}` already exists")]
    DuplicateMilestone { milestone_id: String },

    #[error("milestone `{milestone_id}` not found")]
    MilestoneNotFound { milestone_id: String },

    #[error("evidence `{evidence_id}` is already attached to milestone `{milestone_id}`")]
    DuplicateEvidence {
        milestone_id: String,
        evidence_id: String,
    },

    #[error("insufficient reserve units: requested {requested}, available {available}")]
    InsufficientReserve { requested: u64, available: u64 },

    #[error(
        "insufficient allocation on milestone `{milestone_id}`: requested {requested}, available {available}"
    )]
    InsufficientAllocation {
        milestone_id: String,
        requested: u64,
        available: u64,
    },

    #[error("cannot reallocate units from milestone `{milestone_id}` to itself")]
    SameMilestoneReallocation { milestone_id: String },

    #[error("invalid transition on milestone `{milestone_id}` in status `{current:?}` for action `{action}`")]
    InvalidMilestoneTransition {
        milestone_id: String,
        current: MilestoneStatus,
        action: &'static str,
    },

    #[error("invalid SHA-256 hex digest `{hash}`: expected 64 hexadecimal characters")]
    InvalidHashFormat { hash: String },

    #[error("milestone `{milestone_id}` cannot be approved without attached evidence")]
    MissingEvidence { milestone_id: String },

    #[error(
        "evidence hash mismatch on milestone `{milestone_id}`: expected `{expected}`, got `{actual}`"
    )]
    EvidenceHashMismatch {
        milestone_id: String,
        expected: String,
        actual: String,
    },

    #[error("arithmetic overflow during `{context}`")]
    ArithmeticOverflow { context: &'static str },

    #[error("invalid audit sequence number: expected {expected}, found {actual}")]
    InvalidSequence { expected: u64, actual: u64 },

    #[error(
        "broken audit chain link at seq {seq}: expected prev_hash `{expected}`, found `{actual}`"
    )]
    BrokenChainLink {
        seq: u64,
        expected: String,
        actual: String,
    },

    #[error("tampered audit event hash at seq {seq}: expected `{expected}`, found `{actual}`")]
    TamperedEventHash {
        seq: u64,
        expected: String,
        actual: String,
    },

    #[error("ledger event log is empty or missing genesis initialization event")]
    LedgerNotInitialized,

    #[error("ledger is already initialized")]
    LedgerAlreadyInitialized,

    #[error("event serialization failed: {0}")]
    Serialization(String),
}

/// SHA-256 fingerprinted artifact attached to a milestone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub evidence_id: String,
    pub artifact_uri: String,
    pub sha256_hash: String,
    pub description: String,
    pub submitted_by: String,
    pub submitted_at_ms: u64,
}

/// Materialized governance state for a single milestone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MilestoneState {
    pub id: String,
    pub title: String,
    pub sector: String,
    pub owner: String,
    pub allocated_units: u64,
    pub initial_allocated_units: u64,
    pub status: MilestoneStatus,
    pub expected_evidence_hash: Option<String>,
    pub evidence: Vec<EvidenceRecord>,
    pub approved_evidence_hash: Option<String>,
    pub approved_by: Option<String>,
    pub approved_at_ms: Option<u64>,
    pub approval_note: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

/// Aggregated portfolio balances derived from the ledger state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocationSummary {
    pub total_pool_units: u64,
    pub reserve_units: u64,
    pub active_allocated_units: u64,
    pub approved_allocated_units: u64,
    pub milestone_count: usize,
    pub approved_milestone_count: usize,
    pub event_count: usize,
}

/// Input parameters for allocating a new milestone from reserve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocateMilestoneInput {
    pub milestone_id: String,
    pub title: String,
    pub sector: String,
    pub owner: String,
    pub allocated_units: u64,
    pub expected_evidence_hash: Option<String>,
    pub actor: String,
    pub timestamp_ms: u64,
}

/// Input parameters for attaching an evidence artifact to an active milestone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachEvidenceInput {
    pub milestone_id: String,
    pub evidence_id: String,
    pub artifact_uri: String,
    pub sha256_hash: String,
    pub description: String,
    pub actor: String,
    pub timestamp_ms: u64,
}

/// Input parameters for reallocating units between two active milestones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReallocateUnitsInput {
    pub from_milestone_id: String,
    pub to_milestone_id: String,
    pub amount_units: u64,
    pub reason: String,
    pub actor: String,
    pub timestamp_ms: u64,
}

/// Input parameters for evidence-gated milestone approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApproveMilestoneInput {
    pub milestone_id: String,
    pub evidence_hash: String,
    pub note: String,
    pub actor: String,
    pub timestamp_ms: u64,
}

/// Event-sourced, allocation-first, evidence-gated governance ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GovernanceLedger {
    ledger_id: String,
    currency_label: String,
    total_pool_units: u64,
    reserve_units: u64,
    milestones: BTreeMap<String, MilestoneState>,
    events: Vec<AuditEvent>,
}

impl GovernanceLedger {
    /// Initializes a new governance ledger with a genesis event in the audit chain.
    pub fn new(
        ledger_id: impl Into<String>,
        initial_reserve_units: u64,
        currency_label: impl Into<String>,
        actor: impl Into<String>,
        timestamp_ms: u64,
    ) -> Result<Self, LedgerError> {
        let ledger_id = require_non_empty("ledger_id", ledger_id.into())?;
        let currency_label = require_non_empty("currency_label", currency_label.into())?;
        let actor = require_non_empty("actor", actor.into())?;

        let mut ledger = Self {
            ledger_id: ledger_id.clone(),
            currency_label: currency_label.clone(),
            total_pool_units: 0,
            reserve_units: 0,
            milestones: BTreeMap::new(),
            events: Vec::new(),
        };

        let kind = LedgerEventKind::LedgerInitialized {
            ledger_id,
            initial_reserve_units,
            currency_label,
        };
        ledger.record_event(kind, actor, timestamp_ms)?;
        Ok(ledger)
    }

    /// Reconstructs a ledger by verifying the entire SHA-256 audit chain and replaying events.
    pub fn from_events(events: Vec<AuditEvent>) -> Result<Self, LedgerError> {
        if events.is_empty() {
            return Err(LedgerError::LedgerNotInitialized);
        }

        verify_chain(&events)?;

        let (ledger_id, currency_label) = match &events[0].kind {
            LedgerEventKind::LedgerInitialized {
                ledger_id,
                currency_label,
                ..
            } => (ledger_id.clone(), currency_label.clone()),
            _ => return Err(LedgerError::LedgerNotInitialized),
        };

        let mut ledger = Self {
            ledger_id,
            currency_label,
            total_pool_units: 0,
            reserve_units: 0,
            milestones: BTreeMap::new(),
            events: Vec::new(),
        };

        for event in events {
            ledger.apply_event(&event)?;
            ledger.events.push(event);
        }

        Ok(ledger)
    }

    /// Authorizes additional reserve units and appends a `ReserveAdded` event.
    pub fn add_reserve(
        &mut self,
        amount_units: u64,
        reason: impl Into<String>,
        actor: impl Into<String>,
        timestamp_ms: u64,
    ) -> Result<&AuditEvent, LedgerError> {
        if amount_units == 0 {
            return Err(LedgerError::ZeroAmount {
                operation: "add_reserve",
            });
        }
        let reason = require_non_empty("reason", reason.into())?;
        let actor = require_non_empty("actor", actor.into())?;

        self.record_event(
            LedgerEventKind::ReserveAdded {
                amount_units,
                reason,
            },
            actor,
            timestamp_ms,
        )
    }

    /// Reserves units for a new milestone and appends a `MilestoneAllocated` event.
    pub fn allocate_milestone(
        &mut self,
        input: AllocateMilestoneInput,
    ) -> Result<&AuditEvent, LedgerError> {
        let milestone_id = require_non_empty("milestone_id", input.milestone_id)?;
        let title = require_non_empty("title", input.title)?;
        let sector = require_non_empty("sector", input.sector)?;
        let owner = require_non_empty("owner", input.owner)?;
        let actor = require_non_empty("actor", input.actor)?;

        if input.allocated_units == 0 {
            return Err(LedgerError::ZeroAmount {
                operation: "allocate_milestone",
            });
        }

        let expected_evidence_hash = match input.expected_evidence_hash {
            Some(hash) => Some(normalize_sha256_hex(&hash)?),
            None => None,
        };

        self.record_event(
            LedgerEventKind::MilestoneAllocated {
                milestone_id,
                title,
                sector,
                owner,
                allocated_units: input.allocated_units,
                expected_evidence_hash,
            },
            actor,
            input.timestamp_ms,
        )
    }

    /// Attaches a SHA-256 fingerprinted evidence artifact to an active milestone.
    pub fn attach_evidence(
        &mut self,
        input: AttachEvidenceInput,
    ) -> Result<&AuditEvent, LedgerError> {
        let milestone_id = require_non_empty("milestone_id", input.milestone_id)?;
        let evidence_id = require_non_empty("evidence_id", input.evidence_id)?;
        let artifact_uri = require_non_empty("artifact_uri", input.artifact_uri)?;
        let description = require_non_empty("description", input.description)?;
        let actor = require_non_empty("actor", input.actor)?;
        let sha256_hash = normalize_sha256_hex(&input.sha256_hash)?;

        self.record_event(
            LedgerEventKind::EvidenceAttached {
                milestone_id,
                evidence_id,
                artifact_uri,
                sha256_hash,
                description,
            },
            actor,
            input.timestamp_ms,
        )
    }

    /// Moves units from one active milestone to another with a mandatory audit reason.
    pub fn reallocate_units(
        &mut self,
        input: ReallocateUnitsInput,
    ) -> Result<&AuditEvent, LedgerError> {
        let from_milestone_id = require_non_empty("from_milestone_id", input.from_milestone_id)?;
        let to_milestone_id = require_non_empty("to_milestone_id", input.to_milestone_id)?;
        let reason = require_non_empty("reason", input.reason)?;
        let actor = require_non_empty("actor", input.actor)?;

        if input.amount_units == 0 {
            return Err(LedgerError::ZeroAmount {
                operation: "reallocate_units",
            });
        }

        self.record_event(
            LedgerEventKind::UnitsReallocated {
                from_milestone_id,
                to_milestone_id,
                amount_units: input.amount_units,
                reason,
            },
            actor,
            input.timestamp_ms,
        )
    }

    /// Cancels an active milestone and returns all of its remaining allocated units to reserve.
    pub fn cancel_milestone(
        &mut self,
        milestone_id: impl Into<String>,
        reason: impl Into<String>,
        actor: impl Into<String>,
        timestamp_ms: u64,
    ) -> Result<&AuditEvent, LedgerError> {
        let milestone_id = require_non_empty("milestone_id", milestone_id.into())?;
        let reason = require_non_empty("reason", reason.into())?;
        let actor = require_non_empty("actor", actor.into())?;

        let returned_units = self
            .milestones
            .get(&milestone_id)
            .ok_or_else(|| LedgerError::MilestoneNotFound {
                milestone_id: milestone_id.clone(),
            })?
            .allocated_units;

        self.record_event(
            LedgerEventKind::MilestoneCancelled {
                milestone_id,
                returned_units,
                reason,
            },
            actor,
            timestamp_ms,
        )
    }

    /// Approves a milestone only if verified evidence with a matching SHA-256 hash exists.
    pub fn approve_milestone(
        &mut self,
        input: ApproveMilestoneInput,
    ) -> Result<&AuditEvent, LedgerError> {
        let milestone_id = require_non_empty("milestone_id", input.milestone_id)?;
        let note = require_non_empty("note", input.note)?;
        let actor = require_non_empty("actor", input.actor)?;
        let evidence_hash = normalize_sha256_hex(&input.evidence_hash)?;

        self.record_event(
            LedgerEventKind::MilestoneApproved {
                milestone_id,
                evidence_hash,
                note,
            },
            actor,
            input.timestamp_ms,
        )
    }

    /// Verifies the integrity of the entire in-memory audit chain.
    pub fn verify_integrity(&self) -> Result<(), LedgerError> {
        verify_chain(&self.events)
    }

    pub fn ledger_id(&self) -> &str {
        &self.ledger_id
    }

    pub fn currency_label(&self) -> &str {
        &self.currency_label
    }

    pub fn reserve_units(&self) -> u64 {
        self.reserve_units
    }

    pub fn total_pool_units(&self) -> u64 {
        self.total_pool_units
    }

    pub fn milestone(&self, milestone_id: &str) -> Option<&MilestoneState> {
        self.milestones.get(milestone_id)
    }

    pub fn milestones(&self) -> &BTreeMap<String, MilestoneState> {
        &self.milestones
    }

    pub fn events(&self) -> &[AuditEvent] {
        &self.events
    }

    pub fn last_event_hash(&self) -> &str {
        self.events
            .last()
            .map(|event| event.hash.as_str())
            .unwrap_or(GENESIS_PREV_HASH)
    }

    pub fn next_seq(&self) -> u64 {
        (self.events.len() as u64).saturating_add(1)
    }

    /// Computes a live summary of reserve, active allocations, and approved allocations.
    pub fn summary(&self) -> AllocationSummary {
        let mut active_allocated_units: u64 = 0;
        let mut approved_allocated_units: u64 = 0;
        let mut approved_milestone_count: usize = 0;

        for milestone in self.milestones.values() {
            match milestone.status {
                MilestoneStatus::Allocated | MilestoneStatus::EvidenceSubmitted => {
                    active_allocated_units =
                        active_allocated_units.saturating_add(milestone.allocated_units);
                }
                MilestoneStatus::Approved => {
                    approved_allocated_units =
                        approved_allocated_units.saturating_add(milestone.allocated_units);
                    approved_milestone_count += 1;
                }
                MilestoneStatus::Cancelled => {}
            }
        }

        AllocationSummary {
            total_pool_units: self.total_pool_units,
            reserve_units: self.reserve_units,
            active_allocated_units,
            approved_allocated_units,
            milestone_count: self.milestones.len(),
            approved_milestone_count,
            event_count: self.events.len(),
        }
    }

    fn record_event(
        &mut self,
        kind: LedgerEventKind,
        actor: String,
        timestamp_ms: u64,
    ) -> Result<&AuditEvent, LedgerError> {
        let seq =
            (self.events.len() as u64)
                .checked_add(1)
                .ok_or(LedgerError::ArithmeticOverflow {
                    context: "next audit sequence",
                })?;
        let prev_hash = self.last_event_hash().to_string();

        let mut event = AuditEvent {
            seq,
            timestamp_ms,
            actor,
            prev_hash,
            kind,
            hash: String::new(),
        };
        event.hash = compute_event_hash(&event)?;

        // Apply state transition before pushing so failed validations leave the log untouched.
        self.apply_event(&event)?;
        self.events.push(event);
        Ok(&self.events[self.events.len() - 1])
    }

    fn apply_event(&mut self, event: &AuditEvent) -> Result<(), LedgerError> {
        match &event.kind {
            LedgerEventKind::LedgerInitialized {
                ledger_id,
                initial_reserve_units,
                currency_label,
            } => {
                if !self.events.is_empty() {
                    return Err(LedgerError::LedgerAlreadyInitialized);
                }
                require_non_empty("ledger_id", ledger_id.clone())?;
                require_non_empty("currency_label", currency_label.clone())?;
                require_non_empty("actor", event.actor.clone())?;

                self.ledger_id = ledger_id.clone();
                self.currency_label = currency_label.clone();
                self.total_pool_units = *initial_reserve_units;
                self.reserve_units = *initial_reserve_units;
                Ok(())
            }
            LedgerEventKind::ReserveAdded {
                amount_units,
                reason,
            } => {
                if *amount_units == 0 {
                    return Err(LedgerError::ZeroAmount {
                        operation: "add_reserve",
                    });
                }
                require_non_empty("reason", reason.clone())?;
                require_non_empty("actor", event.actor.clone())?;

                let next_total = self.total_pool_units.checked_add(*amount_units).ok_or(
                    LedgerError::ArithmeticOverflow {
                        context: "total_pool_units",
                    },
                )?;
                let next_reserve = self.reserve_units.checked_add(*amount_units).ok_or(
                    LedgerError::ArithmeticOverflow {
                        context: "reserve_units",
                    },
                )?;

                self.total_pool_units = next_total;
                self.reserve_units = next_reserve;
                Ok(())
            }
            LedgerEventKind::MilestoneAllocated {
                milestone_id,
                title,
                sector,
                owner,
                allocated_units,
                expected_evidence_hash,
            } => {
                require_non_empty("milestone_id", milestone_id.clone())?;
                require_non_empty("title", title.clone())?;
                require_non_empty("sector", sector.clone())?;
                require_non_empty("owner", owner.clone())?;
                require_non_empty("actor", event.actor.clone())?;

                if *allocated_units == 0 {
                    return Err(LedgerError::ZeroAmount {
                        operation: "allocate_milestone",
                    });
                }

                if self.milestones.contains_key(milestone_id) {
                    return Err(LedgerError::DuplicateMilestone {
                        milestone_id: milestone_id.clone(),
                    });
                }

                if self.reserve_units < *allocated_units {
                    return Err(LedgerError::InsufficientReserve {
                        requested: *allocated_units,
                        available: self.reserve_units,
                    });
                }

                let normalized_expected = match expected_evidence_hash {
                    Some(hash) => Some(normalize_sha256_hex(hash)?),
                    None => None,
                };

                let next_reserve = self.reserve_units.checked_sub(*allocated_units).ok_or(
                    LedgerError::ArithmeticOverflow {
                        context: "reserve_units deduction",
                    },
                )?;

                self.reserve_units = next_reserve;
                self.milestones.insert(
                    milestone_id.clone(),
                    MilestoneState {
                        id: milestone_id.clone(),
                        title: title.clone(),
                        sector: sector.clone(),
                        owner: owner.clone(),
                        allocated_units: *allocated_units,
                        initial_allocated_units: *allocated_units,
                        status: MilestoneStatus::Allocated,
                        expected_evidence_hash: normalized_expected,
                        evidence: Vec::new(),
                        approved_evidence_hash: None,
                        approved_by: None,
                        approved_at_ms: None,
                        approval_note: None,
                        created_at_ms: event.timestamp_ms,
                        updated_at_ms: event.timestamp_ms,
                    },
                );
                Ok(())
            }
            LedgerEventKind::EvidenceAttached {
                milestone_id,
                evidence_id,
                artifact_uri,
                sha256_hash,
                description,
            } => {
                require_non_empty("milestone_id", milestone_id.clone())?;
                require_non_empty("evidence_id", evidence_id.clone())?;
                require_non_empty("artifact_uri", artifact_uri.clone())?;
                require_non_empty("description", description.clone())?;
                require_non_empty("actor", event.actor.clone())?;
                let normalized_hash = normalize_sha256_hex(sha256_hash)?;

                let milestone = self.milestones.get_mut(milestone_id).ok_or_else(|| {
                    LedgerError::MilestoneNotFound {
                        milestone_id: milestone_id.clone(),
                    }
                })?;

                ensure_mutable_status(milestone, "attach_evidence")?;

                if milestone
                    .evidence
                    .iter()
                    .any(|record| record.evidence_id == *evidence_id)
                {
                    return Err(LedgerError::DuplicateEvidence {
                        milestone_id: milestone_id.clone(),
                        evidence_id: evidence_id.clone(),
                    });
                }

                milestone.evidence.push(EvidenceRecord {
                    evidence_id: evidence_id.clone(),
                    artifact_uri: artifact_uri.clone(),
                    sha256_hash: normalized_hash,
                    description: description.clone(),
                    submitted_by: event.actor.clone(),
                    submitted_at_ms: event.timestamp_ms,
                });
                milestone.status = MilestoneStatus::EvidenceSubmitted;
                milestone.updated_at_ms = event.timestamp_ms;
                Ok(())
            }
            LedgerEventKind::UnitsReallocated {
                from_milestone_id,
                to_milestone_id,
                amount_units,
                reason,
            } => {
                require_non_empty("from_milestone_id", from_milestone_id.clone())?;
                require_non_empty("to_milestone_id", to_milestone_id.clone())?;
                require_non_empty("reason", reason.clone())?;
                require_non_empty("actor", event.actor.clone())?;

                if *amount_units == 0 {
                    return Err(LedgerError::ZeroAmount {
                        operation: "reallocate_units",
                    });
                }

                if from_milestone_id == to_milestone_id {
                    return Err(LedgerError::SameMilestoneReallocation {
                        milestone_id: from_milestone_id.clone(),
                    });
                }

                let from_state = self.milestones.get(from_milestone_id).ok_or_else(|| {
                    LedgerError::MilestoneNotFound {
                        milestone_id: from_milestone_id.clone(),
                    }
                })?;
                ensure_mutable_status(from_state, "reallocate_units")?;

                if from_state.allocated_units < *amount_units {
                    return Err(LedgerError::InsufficientAllocation {
                        milestone_id: from_milestone_id.clone(),
                        requested: *amount_units,
                        available: from_state.allocated_units,
                    });
                }

                let to_state = self.milestones.get(to_milestone_id).ok_or_else(|| {
                    LedgerError::MilestoneNotFound {
                        milestone_id: to_milestone_id.clone(),
                    }
                })?;
                ensure_mutable_status(to_state, "reallocate_units")?;

                let next_from = from_state
                    .allocated_units
                    .checked_sub(*amount_units)
                    .ok_or(LedgerError::ArithmeticOverflow {
                        context: "source milestone reallocation",
                    })?;
                let next_to = to_state.allocated_units.checked_add(*amount_units).ok_or(
                    LedgerError::ArithmeticOverflow {
                        context: "target milestone reallocation",
                    },
                )?;

                if let Some(from) = self.milestones.get_mut(from_milestone_id) {
                    from.allocated_units = next_from;
                    from.updated_at_ms = event.timestamp_ms;
                }
                if let Some(to) = self.milestones.get_mut(to_milestone_id) {
                    to.allocated_units = next_to;
                    to.updated_at_ms = event.timestamp_ms;
                }
                Ok(())
            }
            LedgerEventKind::MilestoneCancelled {
                milestone_id,
                returned_units,
                reason,
            } => {
                require_non_empty("milestone_id", milestone_id.clone())?;
                require_non_empty("reason", reason.clone())?;
                require_non_empty("actor", event.actor.clone())?;

                let milestone = self.milestones.get(milestone_id).ok_or_else(|| {
                    LedgerError::MilestoneNotFound {
                        milestone_id: milestone_id.clone(),
                    }
                })?;
                ensure_mutable_status(milestone, "cancel_milestone")?;

                if *returned_units != milestone.allocated_units {
                    return Err(LedgerError::InsufficientAllocation {
                        milestone_id: milestone_id.clone(),
                        requested: *returned_units,
                        available: milestone.allocated_units,
                    });
                }

                let next_reserve = self.reserve_units.checked_add(*returned_units).ok_or(
                    LedgerError::ArithmeticOverflow {
                        context: "reserve_units refund",
                    },
                )?;

                self.reserve_units = next_reserve;
                if let Some(target) = self.milestones.get_mut(milestone_id) {
                    target.allocated_units = 0;
                    target.status = MilestoneStatus::Cancelled;
                    target.updated_at_ms = event.timestamp_ms;
                }
                Ok(())
            }
            LedgerEventKind::MilestoneApproved {
                milestone_id,
                evidence_hash,
                note,
            } => {
                require_non_empty("milestone_id", milestone_id.clone())?;
                require_non_empty("note", note.clone())?;
                require_non_empty("actor", event.actor.clone())?;
                let normalized_hash = normalize_sha256_hex(evidence_hash)?;

                let milestone = self.milestones.get_mut(milestone_id).ok_or_else(|| {
                    LedgerError::MilestoneNotFound {
                        milestone_id: milestone_id.clone(),
                    }
                })?;
                ensure_mutable_status(milestone, "approve_milestone")?;

                if milestone.evidence.is_empty() {
                    return Err(LedgerError::MissingEvidence {
                        milestone_id: milestone_id.clone(),
                    });
                }

                if let Some(pinned) = &milestone.expected_evidence_hash {
                    if normalized_hash != *pinned {
                        return Err(LedgerError::EvidenceHashMismatch {
                            milestone_id: milestone_id.clone(),
                            expected: pinned.clone(),
                            actual: normalized_hash,
                        });
                    }
                }

                let matched = milestone
                    .evidence
                    .iter()
                    .any(|record| record.sha256_hash == normalized_hash);

                if !matched {
                    let expected = milestone
                        .expected_evidence_hash
                        .clone()
                        .or_else(|| milestone.evidence.last().map(|r| r.sha256_hash.clone()))
                        .unwrap_or_default();
                    return Err(LedgerError::EvidenceHashMismatch {
                        milestone_id: milestone_id.clone(),
                        expected,
                        actual: normalized_hash,
                    });
                }

                milestone.status = MilestoneStatus::Approved;
                milestone.approved_evidence_hash = Some(normalized_hash);
                milestone.approved_by = Some(event.actor.clone());
                milestone.approved_at_ms = Some(event.timestamp_ms);
                milestone.approval_note = Some(note.clone());
                milestone.updated_at_ms = event.timestamp_ms;
                Ok(())
            }
        }
    }
}

fn require_non_empty(field: &'static str, value: String) -> Result<String, LedgerError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(LedgerError::EmptyField { field });
    }
    Ok(trimmed.to_string())
}

fn ensure_mutable_status(
    milestone: &MilestoneState,
    action: &'static str,
) -> Result<(), LedgerError> {
    match milestone.status {
        MilestoneStatus::Allocated | MilestoneStatus::EvidenceSubmitted => Ok(()),
        current => Err(LedgerError::InvalidMilestoneTransition {
            milestone_id: milestone.id.clone(),
            current,
            action,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_amounts_and_duplicate_milestone() {
        let mut ledger =
            GovernanceLedger::new("unit-test", 500, "MQ-UNIT", "founder:test", 10).unwrap();

        assert_eq!(
            ledger.add_reserve(0, "Invalid zero", "founder:test", 11),
            Err(LedgerError::ZeroAmount {
                operation: "add_reserve",
            })
        );

        assert_eq!(
            ledger.allocate_milestone(AllocateMilestoneInput {
                milestone_id: "ms-0".to_string(),
                title: "Zero".to_string(),
                sector: "Core".to_string(),
                owner: "owner:a".to_string(),
                allocated_units: 0,
                expected_evidence_hash: None,
                actor: "founder:test".to_string(),
                timestamp_ms: 12,
            }),
            Err(LedgerError::ZeroAmount {
                operation: "allocate_milestone",
            })
        );

        ledger
            .allocate_milestone(AllocateMilestoneInput {
                milestone_id: "ms-1".to_string(),
                title: "One".to_string(),
                sector: "Core".to_string(),
                owner: "owner:a".to_string(),
                allocated_units: 100,
                expected_evidence_hash: None,
                actor: "founder:test".to_string(),
                timestamp_ms: 13,
            })
            .unwrap();

        assert_eq!(
            ledger.allocate_milestone(AllocateMilestoneInput {
                milestone_id: "ms-1".to_string(),
                title: "Duplicate".to_string(),
                sector: "Core".to_string(),
                owner: "owner:a".to_string(),
                allocated_units: 100,
                expected_evidence_hash: None,
                actor: "founder:test".to_string(),
                timestamp_ms: 14,
            }),
            Err(LedgerError::DuplicateMilestone {
                milestone_id: "ms-1".to_string(),
            })
        );
    }

    #[test]
    fn replay_rejects_non_genesis_and_duplicate_genesis_events() {
        let mut non_genesis = AuditEvent {
            seq: 1,
            timestamp_ms: 10,
            actor: "founder:test".to_string(),
            prev_hash: GENESIS_PREV_HASH.to_string(),
            kind: LedgerEventKind::ReserveAdded {
                amount_units: 50,
                reason: "Missing genesis".to_string(),
            },
            hash: String::new(),
        };
        non_genesis.hash = compute_event_hash(&non_genesis).unwrap();
        assert_eq!(
            GovernanceLedger::from_events(vec![non_genesis]),
            Err(LedgerError::LedgerNotInitialized)
        );

        let ledger =
            GovernanceLedger::new("unit-test", 500, "MQ-UNIT", "founder:test", 10).unwrap();
        let mut events = ledger.events().to_vec();
        let mut dup_genesis = AuditEvent {
            seq: 2,
            timestamp_ms: 20,
            actor: "founder:test".to_string(),
            prev_hash: events[0].hash.clone(),
            kind: LedgerEventKind::LedgerInitialized {
                ledger_id: "unit-test-2".to_string(),
                initial_reserve_units: 100,
                currency_label: "MQ-UNIT".to_string(),
            },
            hash: String::new(),
        };
        dup_genesis.hash = compute_event_hash(&dup_genesis).unwrap();
        events.push(dup_genesis);

        assert_eq!(
            GovernanceLedger::from_events(events),
            Err(LedgerError::LedgerAlreadyInitialized)
        );
    }

    #[test]
    fn cancelled_milestone_rejects_further_mutations() {
        let mut ledger =
            GovernanceLedger::new("unit-test", 500, "MQ-UNIT", "founder:test", 10).unwrap();
        ledger
            .allocate_milestone(AllocateMilestoneInput {
                milestone_id: "ms-cancel".to_string(),
                title: "Cancel Me".to_string(),
                sector: "Core".to_string(),
                owner: "owner:a".to_string(),
                allocated_units: 200,
                expected_evidence_hash: None,
                actor: "founder:test".to_string(),
                timestamp_ms: 11,
            })
            .unwrap();
        ledger
            .cancel_milestone("ms-cancel", "Scope retired", "founder:test", 12)
            .unwrap();

        assert_eq!(
            ledger.attach_evidence(AttachEvidenceInput {
                milestone_id: "ms-cancel".to_string(),
                evidence_id: "ev-1".to_string(),
                artifact_uri: "file:///a.bin".to_string(),
                sha256_hash: crate::audit::compute_sha256_hex(b"a"),
                description: "Late artifact".to_string(),
                actor: "owner:a".to_string(),
                timestamp_ms: 13,
            }),
            Err(LedgerError::InvalidMilestoneTransition {
                milestone_id: "ms-cancel".to_string(),
                current: MilestoneStatus::Cancelled,
                action: "attach_evidence",
            })
        );
    }
}
