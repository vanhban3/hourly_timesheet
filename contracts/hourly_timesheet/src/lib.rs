#![no_std]

use soroban_sdk::{contract, contractimpl, contracttype, symbol_short, Address, Env, Symbol};

/// Lifecycle status of a daily timesheet entry.
///
/// Stored as a `u32` discriminator on-chain to keep the on-chain footprint
/// minimal and avoid pulling in extra string types.
const STATUS_PENDING: u32 = 0;
const STATUS_APPROVED: u32 = 1;
const STATUS_DISPUTED: u32 = 2;

/// Max number of hours a worker may log for a single calendar day. A pure
/// sanity check — no real-world calendar is encoded on-chain.
const MAX_HOURS_PER_DAY: u32 = 24;

/// Number of days a "week" covers when computing weekly invoice totals.
const DAYS_PER_WEEK: u64 = 7;

/// Storage keys used by the contract. All keys are namespaced via the
/// `DataKey` enum so that different concerns (project info, daily entries,
/// weekly closures) do not collide in instance storage.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// `(project_id)` -> `ProjectInfo` registering the worker / client /
    /// hourly rate for a project.
    Project(Symbol),
    /// `(project_id, day_index)` -> `EntryRecord` holding the daily entry.
    Entry(Symbol, u64),
    /// `(project_id, week_index)` -> `bool` marking a week as closed.
    Closed(Symbol, u32),
}

/// Per-project metadata registered by the worker when the engagement starts.
#[contracttype]
#[derive(Clone)]
pub struct ProjectInfo {
    pub worker: Address,
    pub client: Address,
    pub hourly_rate: u32,
}

/// A single day's timesheet entry for a project.
///
/// `description_hash` is intended to be a short off-chain description hash
/// (e.g. an IPFS CID or content hash) so the chain never stores large blobs.
/// `reason` is non-empty only when the entry has been disputed.
#[contracttype]
#[derive(Clone)]
pub struct EntryRecord {
    pub hours: u32,
    pub description_hash: Symbol,
    pub status: u32,
    pub reason: Symbol,
}

/// Hourly Timesheet — on-chain timesheet for hourly engagements.
///
/// The contract lets a worker log hours against a project, lets the client
/// approve or dispute each day's entry, lets the worker close a week to mark
/// the invoice snapshot, and exposes read-only helpers for the worker and
/// client to query weekly totals and approval status. No tokens are moved
/// on-chain: settlement happens off-chain using the weekly snapshot.
#[contract]
pub struct HourlyTimesheet;

#[contractimpl]
impl HourlyTimesheet {
    /// Register a new project engagement.
    ///
    /// Called by the worker (who must `require_auth`) to declare the client
    /// they are working for and the agreed hourly rate. Each `project_id`
    /// can only be registered once.
    pub fn register_project(
        env: Env,
        worker: Address,
        client: Address,
        project_id: Symbol,
        hourly_rate: u32,
    ) {
        worker.require_auth();

        if env
            .storage()
            .instance()
            .get::<DataKey, ProjectInfo>(&DataKey::Project(project_id.clone()))
            .is_some()
        {
            panic!("project already registered");
        }

        let info = ProjectInfo {
            worker,
            client,
            hourly_rate,
        };
        env.storage()
            .instance()
            .set(&DataKey::Project(project_id), &info);
    }

    /// Log worked hours for a specific day on a project.
    ///
    /// The worker must `require_auth`. The entry starts in `pending` status
    /// and must be approved (or disputed) by the registered client before
    /// it counts toward the weekly invoice total. `description_hash` is a
    /// short off-chain hash pointing at the work description.
    pub fn log_hours(
        env: Env,
        worker: Address,
        project_id: Symbol,
        day: u64,
        hours: u32,
        description_hash: Symbol,
    ) {
        worker.require_auth();

        let info: ProjectInfo = env
            .storage()
            .instance()
            .get(&DataKey::Project(project_id.clone()))
            .expect("project not found");
        if info.worker != worker {
            panic!("only the registered worker can log hours");
        }
        if hours == 0 || hours > MAX_HOURS_PER_DAY {
            panic!("hours must be between 1 and 24");
        }

        let key = DataKey::Entry(project_id, day);
        if env.storage().instance().get::<DataKey, EntryRecord>(&key).is_some() {
            panic!("entry already logged for this day");
        }

        let record = EntryRecord {
            hours,
            description_hash,
            status: STATUS_PENDING,
            reason: symbol_short!("none"),
        };
        env.storage().instance().set(&key, &record);
    }

    /// Approve a pending entry for a given `(project_id, day)`.
    ///
    /// The registered client must `require_auth`. Re-approving an entry that
    /// is already approved is a no-op; disputing an approved entry is the
    /// client's way of walking back an approval.
    pub fn approve_entry(env: Env, client: Address, project_id: Symbol, day: u64) {
        client.require_auth();

        let info: ProjectInfo = env
            .storage()
            .instance()
            .get(&DataKey::Project(project_id.clone()))
            .expect("project not found");
        if info.client != client {
            panic!("only the registered client can approve");
        }

        let key = DataKey::Entry(project_id, day);
        let mut record: EntryRecord = env
            .storage()
            .instance()
            .get(&key)
            .expect("entry not found");

        if record.status == STATUS_APPROVED {
            return;
        }
        record.status = STATUS_APPROVED;
        record.reason = symbol_short!("none");
        env.storage().instance().set(&key, &record);
    }

    /// Dispute an entry for a given `(project_id, day)` with a short reason.
    ///
    /// The registered client must `require_auth`. Disputed entries are
    /// excluded from the weekly total and from settlement. `reason` is
    /// recorded on-chain so the worker can see why a day was rejected.
    pub fn dispute_entry(
        env: Env,
        client: Address,
        project_id: Symbol,
        day: u64,
        reason: Symbol,
    ) {
        client.require_auth();

        let info: ProjectInfo = env
            .storage()
            .instance()
            .get(&DataKey::Project(project_id.clone()))
            .expect("project not found");
        if info.client != client {
            panic!("only the registered client can dispute");
        }

        let key = DataKey::Entry(project_id, day);
        let mut record: EntryRecord = env
            .storage()
            .instance()
            .get(&key)
            .expect("entry not found");
        record.status = STATUS_DISPUTED;
        record.reason = reason;
        env.storage().instance().set(&key, &record);
    }

    /// Close a week for a project, locking in the weekly invoice snapshot.
    ///
    /// The worker must `require_auth`. Closes are idempotent: closing a week
    /// that is already closed does nothing. Off-chain systems can then read
    /// the weekly total via `get_week_total` and trigger payment using the
    /// project's hourly rate.
    pub fn close_week(env: Env, worker: Address, project_id: Symbol, week: u32) {
        worker.require_auth();

        let info: ProjectInfo = env
            .storage()
            .instance()
            .get(&DataKey::Project(project_id.clone()))
            .expect("project not found");
        if info.worker != worker {
            panic!("only the registered worker can close a week");
        }

        env.storage()
            .instance()
            .set(&DataKey::Closed(project_id, week), &true);
    }

    /// Total approved hours for a project/week.
    ///
    /// Walks the seven days belonging to the week (week `0` covers days
    /// `0..6`, week `1` covers `7..13`, and so on) and sums the hours of
    /// entries that exist and are in `approved` status. Pending and
    /// disputed entries are excluded.
    pub fn get_week_total(env: Env, project_id: Symbol, week: u32) -> u32 {
        let start = (week as u64) * DAYS_PER_WEEK;
        let mut total: u32 = 0;
        for offset in 0u64..DAYS_PER_WEEK {
            let key = DataKey::Entry(project_id.clone(), start + offset);
            if let Some(record) = env.storage().instance().get::<DataKey, EntryRecord>(&key) {
                if record.status == STATUS_APPROVED {
                    total += record.hours;
                }
            }
        }
        total
    }

    /// Returns `true` if the entry for `(project_id, day)` exists and is in
    /// `approved` status. Returns `false` for missing, pending, or disputed
    /// entries — useful for clients to display a green checkmark per day.
    pub fn is_approved(env: Env, project_id: Symbol, day: u64) -> bool {
        let key = DataKey::Entry(project_id, day);
        match env.storage().instance().get::<DataKey, EntryRecord>(&key) {
            Some(record) => record.status == STATUS_APPROVED,
            None => false,
        }
    }
}
