# MenQor Ledger / Ops — Architecture Specification

MenQor Ledger / Ops uses a **Hybrid 2+3 Architecture**:

- **2 Native Client Shells:** Windows desktop (`WinUI 3 / C#`) and Android mobile (`Kotlin / Jetpack Compose`), both rendering the MenQor Holding visual design system with zero web-wrapper compromises.
- **3 Shared Core & Governance Hub Layers:**
  1. **Shared Rust Core (`ledger-core`, `ledger-storage`, `ledger-sync`)** — single source of truth for allocation math, evidence-gated transitions, SHA-256 hash-chain verification, SQLite persistence, and Ed25519 signed delta sync.
  2. **Cross-Platform FFI Bridge (`ledger-ffi`)** — UniFFI / C-ABI bindings projecting the Rust core cleanly into Kotlin (JNI) and C# (P/Invoke).
  3. **Event-Sourced Governance Relay (`services/governance-relay`)** — lightweight append-only `axum` hub enforcing signature checks, hash-chain continuity, and RBAC across devices.

## Hybrid 2+3 System Diagram

```mermaid
flowchart TB
    subgraph Clients["2 Native Platform Shells"]
        WIN["Windows Native App (WinUI 3 / C#)"]
        AND["Android Native App (Kotlin / Jetpack Compose)"]
    end

    subgraph Bridge["Layer 1: Cross-Platform FFI Bridge"]
        FFI["crates/ledger-ffi (UniFFI / C-ABI)"]
    end

    subgraph Core["Layer 2: Shared Offline-First Rust Core"]
        ENGINE["crates/ledger-core (Events, Audit Chain, Engine)"]
        STORE["crates/ledger-storage (SQLite Log & Snapshots)"]
        SYNC["crates/ledger-sync (Ed25519 Delta Batches)"]
    end

    subgraph Hub["Layer 3: Governance Sync Relay Hub"]
        RELAY["services/governance-relay (axum + RBAC)"]
        HUBDB["Append-Only Event Store (SQLite / Postgres)"]
    end

    WIN -->|"C# Interop (P/Invoke)"| FFI
    AND -->|"Kotlin Bindings (JNI)"| FFI
    FFI --> ENGINE
    FFI --> STORE
    FFI --> SYNC
    STORE --> ENGINE
    SYNC --> ENGINE
    STORE <-->|"Signed Delta Batches (HTTPS / JSON)"| RELAY
    RELAY --> HUBDB
    RELAY -->|"Re-verifies Hash Chain & Signatures"| ENGINE
```

## Evidence-Gated Command & Sync Flow

```mermaid
sequenceDiagram
    participant UI as "Native Client (Windows / Android)"
    participant FFI as "ledger-ffi Bridge"
    participant Core as "ledger-core Engine"
    participant Store as "ledger-storage (SQLite)"
    participant Relay as "governance-relay Hub"

    UI->>FFI: "attach_evidence(milestone_id, artifact_uri, bytes)"
    FFI->>Core: "compute_sha256_hex(bytes) & validate format"
    Core-->>Store: "Append EvidenceAttached event (prev_hash -> hash)"
    UI->>FFI: "approve_milestone(milestone_id, evidence_hash, note)"
    FFI->>Core: "Verify non-empty evidence & matching SHA-256"
    Core-->>Store: "Append MilestoneApproved event"
    Store->>Relay: "POST /v1/events/batch (Ed25519 signed delta)"
    Relay->>Core: "verify_chain() & signature validation"
    Relay-->>Store: "200 OK (accepted seq range)"
```

## Layer Responsibilities

| Layer | Component | Responsibility | Phase |
| --- | --- | --- | --- |
| Native Shells | `apps/windows-winui`, `apps/android-compose` | Allocation matrix, evidence capture, biometric/executive sign-off, MenQor visual system | 5–6 |
| FFI Bridge | `crates/ledger-ffi` | Safe typed ABI for Kotlin & C#; zero business logic duplication | 3 |
| Shared Core | `crates/ledger-core` | Allocation/reallocation invariants, evidence gating, SHA-256 `verify_chain`, deterministic replay | 1 |
| Offline Storage | `crates/ledger-storage` | Local append-only event log, materialized read-models, snapshot load with chain check | 2 |
| Signed Sync | `crates/ledger-sync` | Canonical delta batch framing, Ed25519 signature verification, conflict rejection | 2 |
| Relay Hub | `services/governance-relay` | Multi-device fan-out, `/v1/events/batch`, `/v1/events?since_seq=`, `/v1/snapshots/latest`, RBAC | 4 |

## Core Invariants (Enforced in `crates/ledger-core`)

1. **Conservation of Units:** Across every valid state transition,
   `reserve_units + active_allocated_units + approved_allocated_units == total_pool_units`.
2. **Checked Arithmetic:** All balance adjustments use checked addition/subtraction (`LedgerError::ArithmeticOverflow`), never wrapping arithmetic.
3. **Evidence-Gated Approval:** A milestone cannot transition to `Approved` without at least one attached evidence artifact whose normalized 64-character SHA-256 hex digest matches both the approval request and any pinned `expected_evidence_hash`.
4. **Post-Approval Immutability:** Once `Approved` or `Cancelled`, a milestone rejects further evidence attachment, reallocation, cancellation, or duplicate approval.
5. **Tamper-Evident Audit Chain:** Every `AuditEvent` links `prev_hash` to the prior event's SHA-256 digest starting from `GENESIS_PREV_HASH` (64 zeroes) at `seq = 1`. Any payload edit, link break, or sequence gap is rejected by `verify_chain`.
6. **Deterministic Replay:** `GovernanceLedger::from_events` verifies the entire chain before replaying events into a `BTreeMap`-backed state; no wall-clock calls or unordered hash maps live inside the core crate.
