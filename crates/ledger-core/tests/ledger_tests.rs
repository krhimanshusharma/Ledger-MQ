use ledger_core::{
    compute_event_hash, compute_sha256_hex, is_valid_sha256_hex, verify_chain,
    AllocateMilestoneInput, ApproveMilestoneInput, AttachEvidenceInput, GovernanceLedger,
    LedgerError, LedgerEventKind, MilestoneStatus, ReallocateUnitsInput, GENESIS_PREV_HASH,
};

fn base_ledger() -> GovernanceLedger {
    GovernanceLedger::new(
        "menqor-q1-2027",
        1_000,
        "MQ-UNIT",
        "founder:himanshu",
        1_000,
    )
    .expect("ledger initialization should succeed")
}

#[test]
fn valid_full_lifecycle_and_deterministic_replay() {
    let mut ledger = base_ledger();
    assert_eq!(ledger.ledger_id(), "menqor-q1-2027");
    assert_eq!(ledger.currency_label(), "MQ-UNIT");
    assert_eq!(ledger.reserve_units(), 1_000);
    assert_eq!(ledger.total_pool_units(), 1_000);
    assert_eq!(ledger.next_seq(), 2);

    ledger
        .add_reserve(
            200,
            "Q1 strategic reserve expansion",
            "founder:himanshu",
            1_100,
        )
        .expect("reserve expansion should succeed");
    assert_eq!(ledger.reserve_units(), 1_200);
    assert_eq!(ledger.total_pool_units(), 1_200);

    let pinned_hash = compute_sha256_hex(b"ledger-core-spec-v1-signed-artifact");

    ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-core".to_string(),
            title: "Rust Core Engine".to_string(),
            sector: "Software & Research".to_string(),
            owner: "lead:core".to_string(),
            allocated_units: 700,
            expected_evidence_hash: Some(pinned_hash.to_uppercase()),
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_200,
        })
        .expect("ms-core allocation should succeed");

    ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-sync".to_string(),
            title: "Offline Sync Protocol".to_string(),
            sector: "Software & Research".to_string(),
            owner: "lead:sync".to_string(),
            allocated_units: 300,
            expected_evidence_hash: None,
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_300,
        })
        .expect("ms-sync allocation should succeed");

    assert_eq!(ledger.reserve_units(), 200);

    // Reallocate 150 units from ms-core to ms-sync with a mandatory reason.
    ledger
        .reallocate_units(ReallocateUnitsInput {
            from_milestone_id: "ms-core".to_string(),
            to_milestone_id: "ms-sync".to_string(),
            amount_units: 150,
            reason: "Shift budget to cover Ed25519 verification suite".to_string(),
            actor: "approver:ops".to_string(),
            timestamp_ms: 1_400,
        })
        .expect("reallocation should succeed");

    assert_eq!(ledger.milestone("ms-core").unwrap().allocated_units, 550);
    assert_eq!(ledger.milestone("ms-sync").unwrap().allocated_units, 450);

    // Attach evidence to ms-core using lowercase digest derived from the artifact payload.
    ledger
        .attach_evidence(AttachEvidenceInput {
            milestone_id: "ms-core".to_string(),
            evidence_id: "ev-001".to_string(),
            artifact_uri: "file:///evidence/core-spec-v1.pdf".to_string(),
            sha256_hash: pinned_hash.clone(),
            description: "Signed architecture and benchmark report".to_string(),
            actor: "lead:core".to_string(),
            timestamp_ms: 1_500,
        })
        .expect("evidence attachment should succeed");

    assert_eq!(
        ledger.milestone("ms-core").unwrap().status,
        MilestoneStatus::EvidenceSubmitted
    );

    // Approve ms-core using the matching evidence hash.
    ledger
        .approve_milestone(ApproveMilestoneInput {
            milestone_id: "ms-core".to_string(),
            evidence_hash: pinned_hash.clone(),
            note: "All invariants and SHA-256 chain checks verified".to_string(),
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_600,
        })
        .expect("approval should succeed");

    let core_state = ledger.milestone("ms-core").unwrap();
    assert_eq!(core_state.status, MilestoneStatus::Approved);
    assert_eq!(
        core_state.approved_evidence_hash.as_deref(),
        Some(pinned_hash.as_str())
    );
    assert_eq!(core_state.approved_by.as_deref(), Some("founder:himanshu"));
    assert_eq!(core_state.approved_at_ms, Some(1_600));

    // Cancel ms-sync and confirm its units return to reserve cleanly.
    ledger
        .cancel_milestone("ms-sync", "Deferred to Phase 2", "founder:himanshu", 1_700)
        .expect("cancellation should succeed");
    assert_eq!(
        ledger.milestone("ms-sync").unwrap().status,
        MilestoneStatus::Cancelled
    );
    assert_eq!(ledger.milestone("ms-sync").unwrap().allocated_units, 0);
    assert_eq!(ledger.reserve_units(), 650);

    // Verify conservation of units invariant.
    let summary = ledger.summary();
    assert_eq!(summary.total_pool_units, 1_200);
    assert_eq!(summary.reserve_units, 650);
    assert_eq!(summary.active_allocated_units, 0);
    assert_eq!(summary.approved_allocated_units, 550);
    assert_eq!(summary.milestone_count, 2);
    assert_eq!(summary.approved_milestone_count, 1);
    assert_eq!(summary.event_count, ledger.events().len());
    assert_eq!(
        summary.reserve_units + summary.active_allocated_units + summary.approved_allocated_units,
        summary.total_pool_units
    );

    // Verify chain integrity and deterministic full-state replay via JSON round-trip.
    ledger.verify_integrity().expect("chain must be valid");
    let json = serde_json::to_string(ledger.events()).expect("events should serialize");
    let decoded_events = serde_json::from_str(&json).expect("events should deserialize");
    let replayed =
        GovernanceLedger::from_events(decoded_events).expect("replay should reconstruct state");
    assert_eq!(ledger, replayed);
}

#[test]
fn rejects_insufficient_reserve_and_insufficient_allocation() {
    let mut ledger = base_ledger();
    let events_before = ledger.events().len();

    let err = ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-oversized".to_string(),
            title: "Oversized Initiative".to_string(),
            sector: "Research".to_string(),
            owner: "lead:r".to_string(),
            allocated_units: 1_500,
            expected_evidence_hash: None,
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_100,
        })
        .unwrap_err();
    assert_eq!(
        err,
        LedgerError::InsufficientReserve {
            requested: 1_500,
            available: 1_000,
        }
    );
    assert_eq!(ledger.events().len(), events_before);
    assert_eq!(ledger.reserve_units(), 1_000);

    ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-a".to_string(),
            title: "Alpha".to_string(),
            sector: "Core".to_string(),
            owner: "lead:a".to_string(),
            allocated_units: 400,
            expected_evidence_hash: None,
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_200,
        })
        .unwrap();

    ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-b".to_string(),
            title: "Beta".to_string(),
            sector: "Core".to_string(),
            owner: "lead:b".to_string(),
            allocated_units: 300,
            expected_evidence_hash: None,
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_300,
        })
        .unwrap();

    let count_before_realloc = ledger.events().len();
    let realloc_err = ledger
        .reallocate_units(ReallocateUnitsInput {
            from_milestone_id: "ms-a".to_string(),
            to_milestone_id: "ms-b".to_string(),
            amount_units: 401,
            reason: "Attempt over-allocation transfer".to_string(),
            actor: "approver:ops".to_string(),
            timestamp_ms: 1_400,
        })
        .unwrap_err();
    assert_eq!(
        realloc_err,
        LedgerError::InsufficientAllocation {
            milestone_id: "ms-a".to_string(),
            requested: 401,
            available: 400,
        }
    );

    // Ensure failed reallocation did not mutate balances or append to the audit log.
    assert_eq!(ledger.milestone("ms-a").unwrap().allocated_units, 400);
    assert_eq!(ledger.milestone("ms-b").unwrap().allocated_units, 300);
    assert_eq!(ledger.events().len(), count_before_realloc);

    let same_err = ledger
        .reallocate_units(ReallocateUnitsInput {
            from_milestone_id: "ms-a".to_string(),
            to_milestone_id: "ms-a".to_string(),
            amount_units: 10,
            reason: "No-op transfer".to_string(),
            actor: "approver:ops".to_string(),
            timestamp_ms: 1_500,
        })
        .unwrap_err();
    assert_eq!(
        same_err,
        LedgerError::SameMilestoneReallocation {
            milestone_id: "ms-a".to_string(),
        }
    );
}

#[test]
fn rejects_missing_evidence_and_mismatched_or_invalid_hashes() {
    let mut ledger = base_ledger();
    let expected_hash = compute_sha256_hex(b"expected-artifact-bytes");
    let wrong_hash = compute_sha256_hex(b"different-artifact-bytes");

    assert!(is_valid_sha256_hex(&expected_hash));
    assert!(!is_valid_sha256_hex("not-a-valid-sha256"));

    ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-pinned".to_string(),
            title: "Pinned Hash Milestone".to_string(),
            sector: "Governance".to_string(),
            owner: "lead:sec".to_string(),
            allocated_units: 500,
            expected_evidence_hash: Some(expected_hash.clone()),
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_100,
        })
        .unwrap();

    // 1. Approving before attaching any evidence fails.
    let missing_err = ledger
        .approve_milestone(ApproveMilestoneInput {
            milestone_id: "ms-pinned".to_string(),
            evidence_hash: expected_hash.clone(),
            note: "Premature approval".to_string(),
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_200,
        })
        .unwrap_err();
    assert_eq!(
        missing_err,
        LedgerError::MissingEvidence {
            milestone_id: "ms-pinned".to_string(),
        }
    );

    // 2. Attaching evidence with an invalid digest format fails.
    let bad_format_err = ledger
        .attach_evidence(AttachEvidenceInput {
            milestone_id: "ms-pinned".to_string(),
            evidence_id: "ev-bad".to_string(),
            artifact_uri: "file:///evidence/bad.bin".to_string(),
            sha256_hash: "xyz-123".to_string(),
            description: "Corrupted digest".to_string(),
            actor: "lead:sec".to_string(),
            timestamp_ms: 1_250,
        })
        .unwrap_err();
    assert_eq!(
        bad_format_err,
        LedgerError::InvalidHashFormat {
            hash: "xyz-123".to_string(),
        }
    );

    // 3. Attaching a mismatched artifact blocks approval against the pinned hash.
    ledger
        .attach_evidence(AttachEvidenceInput {
            milestone_id: "ms-pinned".to_string(),
            evidence_id: "ev-wrong".to_string(),
            artifact_uri: "file:///evidence/wrong.pdf".to_string(),
            sha256_hash: wrong_hash.clone(),
            description: "Wrong artifact upload".to_string(),
            actor: "lead:sec".to_string(),
            timestamp_ms: 1_300,
        })
        .unwrap();

    let pinned_mismatch = ledger
        .approve_milestone(ApproveMilestoneInput {
            milestone_id: "ms-pinned".to_string(),
            evidence_hash: wrong_hash.clone(),
            note: "Attempt approve with wrong artifact".to_string(),
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_350,
        })
        .unwrap_err();
    assert_eq!(
        pinned_mismatch,
        LedgerError::EvidenceHashMismatch {
            milestone_id: "ms-pinned".to_string(),
            expected: expected_hash.clone(),
            actual: wrong_hash.clone(),
        }
    );

    // 4. Passing the expected pinned hash before that artifact is attached also fails.
    let unattached_mismatch = ledger
        .approve_milestone(ApproveMilestoneInput {
            milestone_id: "ms-pinned".to_string(),
            evidence_hash: expected_hash.clone(),
            note: "Expected artifact not attached yet".to_string(),
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_360,
        })
        .unwrap_err();
    assert_eq!(
        unattached_mismatch,
        LedgerError::EvidenceHashMismatch {
            milestone_id: "ms-pinned".to_string(),
            expected: expected_hash.clone(),
            actual: expected_hash.clone(),
        }
    );

    // 5. Unpinned milestone also rejects approval with a hash that is not attached.
    ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-unpinned".to_string(),
            title: "Unpinned Milestone".to_string(),
            sector: "Research".to_string(),
            owner: "lead:r".to_string(),
            allocated_units: 250,
            expected_evidence_hash: None,
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_400,
        })
        .unwrap();
    ledger
        .attach_evidence(AttachEvidenceInput {
            milestone_id: "ms-unpinned".to_string(),
            evidence_id: "ev-1".to_string(),
            artifact_uri: "file:///evidence/report.pdf".to_string(),
            sha256_hash: expected_hash.clone(),
            description: "Valid report".to_string(),
            actor: "lead:r".to_string(),
            timestamp_ms: 1_450,
        })
        .unwrap();

    let unpinned_mismatch = ledger
        .approve_milestone(ApproveMilestoneInput {
            milestone_id: "ms-unpinned".to_string(),
            evidence_hash: wrong_hash.clone(),
            note: "Hash mismatch against attached evidence".to_string(),
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_500,
        })
        .unwrap_err();
    assert_eq!(
        unpinned_mismatch,
        LedgerError::EvidenceHashMismatch {
            milestone_id: "ms-unpinned".to_string(),
            expected: expected_hash,
            actual: wrong_hash,
        }
    );
}

#[test]
fn detects_tampered_chain_payload_links_and_sequence() {
    let mut ledger = base_ledger();
    ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-1".to_string(),
            title: "Phase 1 Core".to_string(),
            sector: "Software".to_string(),
            owner: "lead:core".to_string(),
            allocated_units: 400,
            expected_evidence_hash: None,
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_100,
        })
        .unwrap();
    let ev_hash = compute_sha256_hex(b"verified-evidence");
    ledger
        .attach_evidence(AttachEvidenceInput {
            milestone_id: "ms-1".to_string(),
            evidence_id: "ev-1".to_string(),
            artifact_uri: "file:///evidence/p1.tar.gz".to_string(),
            sha256_hash: ev_hash.clone(),
            description: "CI build log".to_string(),
            actor: "lead:core".to_string(),
            timestamp_ms: 1_200,
        })
        .unwrap();
    ledger
        .approve_milestone(ApproveMilestoneInput {
            milestone_id: "ms-1".to_string(),
            evidence_hash: ev_hash,
            note: "Approved".to_string(),
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_300,
        })
        .unwrap();

    // Baseline check passes.
    assert!(verify_chain(ledger.events()).is_ok());

    // 1. Mutating an event payload without updating its hash fails tamper detection.
    let mut tampered_payload = ledger.events().to_vec();
    if let LedgerEventKind::MilestoneAllocated {
        allocated_units, ..
    } = &mut tampered_payload[1].kind
    {
        *allocated_units = 999;
    }
    let payload_err = verify_chain(&tampered_payload).unwrap_err();
    assert!(matches!(
        payload_err,
        LedgerError::TamperedEventHash { seq: 2, .. }
    ));
    assert_eq!(
        GovernanceLedger::from_events(tampered_payload).unwrap_err(),
        payload_err
    );

    // 2. Re-hashing a tampered event breaks the next event's prev_hash linkage.
    let mut broken_link = ledger.events().to_vec();
    broken_link[1].actor = "attacker:spoof".to_string();
    broken_link[1].hash = compute_event_hash(&broken_link[1]).unwrap();
    let link_err = verify_chain(&broken_link).unwrap_err();
    assert!(matches!(
        link_err,
        LedgerError::BrokenChainLink { seq: 3, .. }
    ));

    // 3. Altering genesis prev_hash fails link verification at seq 1.
    let mut bad_genesis = ledger.events().to_vec();
    bad_genesis[0].prev_hash = "f".repeat(64);
    bad_genesis[0].hash = compute_event_hash(&bad_genesis[0]).unwrap();
    let genesis_err = verify_chain(&bad_genesis).unwrap_err();
    assert_eq!(
        genesis_err,
        LedgerError::BrokenChainLink {
            seq: 1,
            expected: GENESIS_PREV_HASH.to_string(),
            actual: "f".repeat(64),
        }
    );

    // 4. Deleting a middle event creates a sequence discontinuity.
    let mut missing_event = ledger.events().to_vec();
    missing_event.remove(1);
    let seq_err = verify_chain(&missing_event).unwrap_err();
    assert_eq!(
        seq_err,
        LedgerError::InvalidSequence {
            expected: 2,
            actual: 3,
        }
    );

    // 5. Empty event slice cannot initialize a ledger.
    assert_eq!(
        GovernanceLedger::from_events(Vec::new()).unwrap_err(),
        LedgerError::LedgerNotInitialized
    );
}

#[test]
fn enforces_post_approval_immutability_and_input_hygiene() {
    let mut ledger = base_ledger();
    let ev_hash = compute_sha256_hex(b"final-audit-bundle");

    ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-locked".to_string(),
            title: "Locked Milestone".to_string(),
            sector: "Research".to_string(),
            owner: "lead:res".to_string(),
            allocated_units: 300,
            expected_evidence_hash: None,
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_100,
        })
        .unwrap();
    ledger
        .allocate_milestone(AllocateMilestoneInput {
            milestone_id: "ms-other".to_string(),
            title: "Other Milestone".to_string(),
            sector: "Research".to_string(),
            owner: "lead:res".to_string(),
            allocated_units: 200,
            expected_evidence_hash: None,
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_150,
        })
        .unwrap();

    // Blank reallocation reason must be rejected.
    assert_eq!(
        ledger
            .reallocate_units(ReallocateUnitsInput {
                from_milestone_id: "ms-locked".to_string(),
                to_milestone_id: "ms-other".to_string(),
                amount_units: 50,
                reason: "   ".to_string(),
                actor: "founder:himanshu".to_string(),
                timestamp_ms: 1_175,
            })
            .unwrap_err(),
        LedgerError::EmptyField { field: "reason" }
    );

    ledger
        .attach_evidence(AttachEvidenceInput {
            milestone_id: "ms-locked".to_string(),
            evidence_id: "ev-final".to_string(),
            artifact_uri: "file:///evidence/final.pdf".to_string(),
            sha256_hash: ev_hash.clone(),
            description: "Final signed bundle".to_string(),
            actor: "lead:res".to_string(),
            timestamp_ms: 1_200,
        })
        .unwrap();

    // Duplicate evidence IDs on the same milestone are rejected.
    assert_eq!(
        ledger
            .attach_evidence(AttachEvidenceInput {
                milestone_id: "ms-locked".to_string(),
                evidence_id: "ev-final".to_string(),
                artifact_uri: "file:///evidence/dup.pdf".to_string(),
                sha256_hash: ev_hash.clone(),
                description: "Duplicate".to_string(),
                actor: "lead:res".to_string(),
                timestamp_ms: 1_210,
            })
            .unwrap_err(),
        LedgerError::DuplicateEvidence {
            milestone_id: "ms-locked".to_string(),
            evidence_id: "ev-final".to_string(),
        }
    );

    ledger
        .approve_milestone(ApproveMilestoneInput {
            milestone_id: "ms-locked".to_string(),
            evidence_hash: ev_hash,
            note: "Locked for audit".to_string(),
            actor: "founder:himanshu".to_string(),
            timestamp_ms: 1_300,
        })
        .unwrap();

    // Once approved, reallocation and cancellation are prohibited.
    assert_eq!(
        ledger
            .reallocate_units(ReallocateUnitsInput {
                from_milestone_id: "ms-locked".to_string(),
                to_milestone_id: "ms-other".to_string(),
                amount_units: 50,
                reason: "Attempt post-approval drain".to_string(),
                actor: "founder:himanshu".to_string(),
                timestamp_ms: 1_400,
            })
            .unwrap_err(),
        LedgerError::InvalidMilestoneTransition {
            milestone_id: "ms-locked".to_string(),
            current: MilestoneStatus::Approved,
            action: "reallocate_units",
        }
    );

    assert_eq!(
        ledger
            .cancel_milestone(
                "ms-locked",
                "Attempt post-approval cancel",
                "founder:himanshu",
                1_450
            )
            .unwrap_err(),
        LedgerError::InvalidMilestoneTransition {
            milestone_id: "ms-locked".to_string(),
            current: MilestoneStatus::Approved,
            action: "cancel_milestone",
        }
    );
}
