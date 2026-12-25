# MenQor Ledger / Ops — Master Autonomous Build Roadmap

**Parent Brand:** MenQor Holding (Software & Research Sector)  
**Product Category:** Allocation-first, evidence-gated governance command system (NOT a kanban board or ticket tracker like Jira/Trello).  
**Target Platforms:** Native Windows (WinUI 3 / C#) + Native Android (Kotlin / Jetpack Compose)  
**Architecture:** Hybrid (Shared Rust Core + Native Shells + Event-Sourced Governance Hub)

## Autonomous Agent Operating Rules
1. Always read this `ROADMAP.md` first and find the **first incomplete phase** (marked `[ ]`).
2. Implement **all deliverables** for that phase with zero placeholder TODOs in production code.
3. Run all build, lint, and test commands for that phase. Diagnose and fix any errors automatically until all checks pass.
4. Update completed items in `ROADMAP.md` from `[ ]` to `[x]` and append a short `Phase Completion Log` entry with date, PR/commit summary, and test results.
5. Open a Pull Request (or push to a phase branch `phase-N-...`) and report a concise summary for mobile approval. Do NOT ask for intermediate step-by-step confirmation.

## Brand & Visual Design System (Apply across Windows & Android)
- **Deep Obsidian Shell:** `#05070B` / `#0A0E14`
- **Cool Stone Frosted Surfaces:** `#C6D1DA` / `#A5BAC9` (with frosted glass blur spec)
- **Granite Slate Borders:** `#4E738A` / `#375365`
- **Sky Blue Primary CTA / Active State Only:** `#007DB4` / `#38A3D1`
- **Crisp Off-White Text on Dark:** `#F4F7FA`
- **Typography:** `Playfair Display` (headings, authority metrics) + `Inter` (UI controls, tables, uppercase tracked eyebrow labels `0.14em–0.18em`)

---

## Phase 1: Shared Core Engine & CI Foundation (Rust)
- [x] Create Cargo workspace (`Cargo.toml`) and `crates/ledger-core` (`serde`, `serde_json`, `sha2`, `hex`, `thiserror`).
- [x] Implement `events.rs` (`MilestoneStatus`, `LedgerEventKind`, `AuditEvent`).
- [x] Implement `audit.rs` (`compute_event_hash`, `verify_chain` with SHA-256 tamper detection).
- [x] Implement `engine.rs` (`GovernanceLedger`, `MilestoneState`, `LedgerError`, allocation/reallocation math, evidence-gated approval).
- [x] Write full unit & integration test suite (`tests/ledger_tests.rs`) covering valid lifecycle, insufficient allocation, missing/mismatched evidence hash, and tampered chain detection.
- [x] Add `docs/architecture.md` (Mermaid diagram of hybrid 2+3 architecture) and `docs/design_tokens.md`.
- [x] Add `.github/workflows/ci.yml` running `cargo test --workspace` and `cargo clippy --all-targets`.
- **Verification:** `cargo test --workspace && cargo clippy --all-targets -- -D warnings`

## Phase 2: Offline-First SQLite Storage & Signed Sync Protocol
- [ ] Create `crates/ledger-storage` using SQLite (`rusqlite` or `sqlx`) to persist append-only events, materialized milestone read-models, and signed snapshots.
- [ ] Implement snapshot creation, full state replay from event log, and chain verification on load.
- [ ] Add `docs/sync_protocol.md` + JSON schemas for signed delta batches, conflict rejection (append-only sequence/hash rules), and offline retry queues.
- [ ] Create `crates/ledger-sync` implementing delta batch serialization, Ed25519 signature verification (`ed25519-dalek`), and deterministic merge/validation tests.
- **Verification:** `cargo test --workspace` (including storage persistence & sync signature tests).

## Phase 3: Cross-Platform FFI Bridge (UniFFI / C-ABI)
- [ ] Create `crates/ledger-ffi` exposing `ledger-core`, `ledger-storage`, and `ledger-sync` cleanly via UniFFI (or C-ABI) for both Kotlin (Android) and C# (Windows).
- [ ] Generate/define bindings for: initialize local ledger DB, allocate milestone, attach evidence (with SHA-256 file/payload hashing), reallocate units, approve milestone, verify audit chain, export/import sync batch.
- [ ] Add automated FFI contract tests and update CI workflow.
- **Verification:** `cargo test --workspace` + binding generation check passes in CI.

## Phase 4: Governance Sync Relay Server (Lightweight Hub)
- [ ] Create `services/governance-relay` (Rust `axum` + SQLite/Postgres adapter) as the append-only multi-device event relay.
- [ ] Implement endpoints: `POST /v1/events/batch` (verifies signatures & hash chain), `GET /v1/events?since_seq=...`, `GET /v1/snapshots/latest`, and `GET /health`.
- [ ] Add RBAC token middleware (Founder/Approver/Contributor roles) and end-to-end sync integration tests simulating Windows + Android offline/online sync.
- **Verification:** `cargo test --workspace` (all relay + multi-client sync tests pass).

## Phase 5: Android Native App (Kotlin / Jetpack Compose)
- [ ] Scaffold `apps/android-compose` with Gradle, Jetpack Compose, Material 3 customized with `MenqorTheme.kt` (exact MenQor Holding palette & typography).
- [ ] Wire `ledger-ffi` JNI bindings + local SQLite path + WorkManager background sync worker.
- [ ] Build core screens:
  1. **Governance Ledger Home:** Allocation overview, reserve balance, active milestones, chain-integrity badge.
  2. **Milestone Detail & Evidence Capture:** Attach photo/document/URI (auto SHA-256 hash) and view audit trail.
  3. **Executive Approval Queue:** Biometric/confirm sign-off gated strictly by verified evidence.
  4. **Reallocation Sheet:** Move units between milestones with mandatory reason log.
- [ ] Add Android unit/UI tests and Gradle CI build check (`.github/workflows/android.yml`).
- **Verification:** `./gradlew testDebugUnitTest assembleDebug` passes in CI.

## Phase 6: Windows Native App (WinUI 3 / C#) & Release Packaging
- [ ] Scaffold `apps/windows-winui` with `ThemeTokens.xaml` (Deep Obsidian shell, Cool Stone frosted cards, Granite borders, Sky Blue CTAs, Playfair Display + Inter).
- [ ] Wire `ledger-ffi` C# interop + local encrypted SQLite storage + background sync client.
- [ ] Build desktop command screens:
  1. **Multi-Pane Allocation Matrix:** Portfolio/sector overview, allocated vs. reserve units, and timeline view.
  2. **Dependency & Audit Inspector:** Visual timeline + full SHA-256 audit log viewer with one-click chain verification.
  3. **Evidence & Sign-Off Drawer:** Review attached artifacts and approve/reallocate.
- [ ] Add Windows CI build workflow (`.github/workflows/windows.yml`), release checklist, and `README.md` with install/build guides for Windows & Android.
- **Verification:** Windows build + core interop tests pass; full end-to-end checklist verified.

---

## Phase Completion Log
*(Agent appends completed phase summaries here)*

### Phase 1: Shared Core Engine & CI Foundation (Rust) — 2026-12-25
- **Branch:** `phase-1-shared-core-engine` (PR against `main`)
- **Summary:** Scaffolded Cargo workspace and `crates/ledger-core` (`events.rs`, `audit.rs`, `engine.rs`, `lib.rs`) implementing allocation/reallocation math, evidence-gated approvals, deterministic replay, and SHA-256 hash-chain tamper detection. Added integration and unit tests, `docs/architecture.md` (hybrid 2+3 Mermaid diagrams), `docs/design_tokens.md` (MenQor Holding design system), `.github/workflows/ci.yml`, and `.gitignore`.
- **Verification:** `cargo fmt --all -- --check` passed; `cargo test --workspace` passed (6 unit tests + 5 integration tests, 0 failed); `cargo clippy --all-targets -- -D warnings` passed with 0 warnings.
