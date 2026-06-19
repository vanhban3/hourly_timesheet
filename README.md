# hourly_timesheet

## Project Title
hourly_timesheet — On-chain Hourly Timesheet for Freelancers and Clients

## Project Description
Hourly engagements between freelancers and clients are still tracked in spreadsheets, chat threads, and email threads, which makes disputes over what was actually worked — and at what rate — a weekly occurrence. `hourly_timesheet` moves the timesheet on-chain: the worker logs the hours they worked for a given project and day, the client reviews and approves (or disputes) each entry, and the worker closes the week to lock in an immutable invoice snapshot. Weekly totals and per-day approval status are read directly from the contract, so both sides can settle against the same source of truth without trusting each other's bookkeeping.

The contract does not move any tokens on-chain. Settlement still happens off-chain (bank transfer, USDC, etc.), but the dispute and approval trail is fully auditable on Stellar.

## Project Vision
The long-term vision is a "lightweight HR layer" for the on-chain economy: any hourly engagement — a developer doing a Sprint for a DAO, a designer billing a startup, a tutor billing a student — should be able to spin up a tamper-proof timesheet in seconds, with no platform lock-in. By making the contract minimal, permissionless per project, and free of custodied funds, `hourly_timesheet` aims to become a default building block for gig work, bounties, and DAO payroll flows on Stellar and Soroban.

## Key Features
- **Project registration** — the worker onboards a new engagement by registering the client, the agreed hourly rate, and a short `project_id` (one-time per project).
- **Daily hour logging** — the worker submits a daily entry with the number of hours worked and a short `description_hash` (e.g. an IPFS CID) pointing at the work performed.
- **Client approval flow** — the client approves or disputes each day with an explicit `reason` symbol, giving both sides a clear audit trail.
- **Weekly invoice snapshot** — the worker can close a week to mark it as the final invoice for that period; closes are idempotent.
- **Read-only queries** — `get_week_total` returns the total approved hours for a project/week, and `is_approved` returns whether a specific day was approved — both safe to call from a frontend.
- **Strict authorization** — every state-changing call is gated by `require_auth` and a role check, so a worker can never approve their own hours and a client can never log hours on the worker's behalf.

## Contract

- **Network:** Stellar Testnet (Public)
- **Scope:** work dApp — see `contracts/hourly_timesheet/src/lib.rs` for the full hourly_timesheet business logic.
- **Functions exposed:** see `Key Features` above and the `pub fn` list in `lib.rs`.
- **Contract ID:** `CDXJ6VH2U3O7BV7UZWUVSUINWCXVO3IV624AJLCXIX7TSI7EVUPHWAJT`
- **Explorer template:** `https://stellar.expert/explorer/testnet/tx/89aa5cb4006cb0ef96108cc83a27e1ea6f6a5f8a46c62884f2dc4d96df6af326`


## Future Scope
- **On-chain settlement** — extend the contract to optionally escrow payment in a Stellar asset (USDC) at project registration and release funds automatically when a week is closed with all entries approved.
- **Milestone-based variants** — add a fixed-price project type alongside the hourly model, with deliverable hashes and partial-release flows.
- **Dispute resolution DAO** — when a worker and a client disagree on a disputed entry, route the dispute to a small DAO of arbiters whose vote decides the entry's final status.
- **Multi-worker projects** — generalize beyond one worker per project to support teams logging hours against a shared project, with a per-worker breakdown in the weekly total.
- **Frontend dashboard** — a React + Freighter frontend showing a calendar view of approvals, a weekly invoice card, and one-click approve/dispute buttons for the client.
- **Notifications via events** — emit Soroban events on each `log_hours` / `approve_entry` / `dispute_entry` so off-chain indexers and frontends can react in real time.
- **Cross-project worker profile** — aggregate a worker's approved hours across all of their projects into a public, verifiable reputation score.

## Profile

- **Name:** <!-- Fill github name -->
- **Project:** `hourly_timesheet` (work)
- **Built with:** Soroban SDK 25, Rust, Stellar Testnet
