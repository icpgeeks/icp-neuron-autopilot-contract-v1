use candid::Principal;
use common_canister_impl::stable_structures::CBor;
use common_canister_types::{SortingOrder, TimestampMillis};
use common_contract_api::init_contract::InitContractArgs;
use contract_canister_api::{
    get_storage_events::{IdentifiedStorageEvent, StorageEvent},
    get_storage_information_query::GetStorageInformationError,
    set_fallback_vote::SetFallbackVoteError,
    types::events::{CycleBalanceSample, EventId},
    types::storage::{
        ActivatedStorage, AutomaticSchedule, FallbackVote, ProcessingError, RunIdentity, RunOrigin,
        RunTerminationReason, StorageConfig,
    },
};
use ic_cdk_timers::TimerId;
use ic_stable_structures::{
    memory_manager::{MemoryId, MemoryManager, VirtualMemory},
    DefaultMemoryImpl, RestrictedMemory, StableBTreeMap, StableCell, MAX_PAGES,
};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod access_tests;
pub(crate) mod adaptive_schedule;
pub(crate) mod adaptive_runtime;
pub(crate) mod cleanup;
mod compact_cbor;
mod event_log;
mod events;
pub mod processing;
mod run_cycle_balances;
pub mod run_data;
pub mod runs;
mod selection;
pub(crate) use selection::BulkNeuronSelection;

use compact_cbor::CompactCbor;
use event_log::EventLog;
use events::{append_storage_event, run_outcome, run_parameters};

use processing::ProcessingTimer;
use run_cycle_balances::PendingRunCycleBalances;
use run_data::{
    AttemptEventKind, BufferedNeuronPage, BufferedProposalPage, NeuronRecord, ProposalLoadWork,
    RequestRecord, RunCard, RunCheckpoint, RunPosition, RunWork, WorkExecution,
};
use runs::{RunUpdate, RunUpdateError, RunsStorage};

type RM = RestrictedMemory<DefaultMemoryImpl>;
type VM = VirtualMemory<RM>;

// A Wasm page is 64 KiB. The manager keeps the existing bucket size when it opens stored data.
const STABLE_MEMORY_BUCKET_PAGES: u16 = 16; // 1 MiB

const CONNECTED_MEMORY_ID: u8 = 15;
const BLOCKED_MEMORY_ID: u8 = 16;

fn memory_sizes() -> (u64, u64) {
    #[cfg(target_arch = "wasm32")]
    {
        let page_bytes = ic_cdk::stable::WASM_PAGE_SIZE_IN_BYTES;
        let heap_bytes = core::arch::wasm32::memory_size(0) as u64 * page_bytes;
        let stable_memory_bytes = ic_cdk::stable::stable_size() * page_bytes;
        (heap_bytes, stable_memory_bytes)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Native model fixtures use host memory and have no Wasm page counters.
        (0, 0)
    }
}

struct ActivationLock {
    operation_id: u64,
    retry_at: TimestampMillis,
}

#[derive(Serialize, Deserialize)]
pub enum StorageState {
    WaitingActivation,
    Activated(ActivatedState),
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ActivatedState {
    pub owner: Principal,
    pub activation_time: TimestampMillis,
    pub config: StorageConfig,
    pub schedule: AutomaticSchedule,
    adaptive: adaptive_runtime::AdaptiveRuntime,
    pub active_run_id: Option<u64>,
    pub last_run_id: Option<u64>,
    /// Zero until the first selection change, then the ID of its latest event.
    pub selection_version: u64,
}

#[derive(Serialize, Deserialize)]
pub struct StorageModel {
    pub initial_cycles: u128,
    pub state: StorageState,
}

pub struct ContractModel {
    init_args: StableCell<CBor<Option<InitContractArgs>>, RM>,
    storage: StableCell<CBor<StorageModel>, RM>,
    events: EventLog,
    connected: StableBTreeMap<u64, EventId, VM>,
    blocked: StableBTreeMap<u64, (), VM>,
    runs: RunsStorage,
    activation_sequence: u64,
    activation_lock: Option<ActivationLock>,
    pub(crate) adaptive_timers: [Option<adaptive_runtime::AdaptiveTimer>; 2],
    processing_timer: Option<ProcessingTimer>,
    health_timer: Option<TimerId>,
    pending_cycle_balances: StableBTreeMap<u64, CBor<PendingRunCycleBalances>, VM>,
    run_start_sample: Option<CycleBalanceSample>,
    neuron_page_buffer: Option<std::rc::Rc<BufferedNeuronPage>>,
    proposal_page_buffer: Option<std::rc::Rc<BufferedProposalPage>>,
}

impl ContractModel {
    pub fn open() -> Self {
        let manager = MemoryManager::init_with_bucket_size(
            RM::new(DefaultMemoryImpl::default(), 10..MAX_PAGES),
            STABLE_MEMORY_BUCKET_PAGES,
        );
        Self {
            init_args: StableCell::init(RM::new(DefaultMemoryImpl::default(), 0..1), CBor(None)),
            storage: StableCell::init(
                RM::new(DefaultMemoryImpl::default(), 1..10),
                CBor(StorageModel {
                    initial_cycles: 0,
                    state: StorageState::WaitingActivation,
                }),
            ),
            events: EventLog::open(&manager),
            connected: StableBTreeMap::init(manager.get(MemoryId::new(CONNECTED_MEMORY_ID))),
            blocked: StableBTreeMap::init(manager.get(MemoryId::new(BLOCKED_MEMORY_ID))),
            runs: RunsStorage::open(&manager),
            activation_sequence: 0,
            activation_lock: None,
            adaptive_timers: [None, None],
            processing_timer: None,
            health_timer: None,
            pending_cycle_balances: run_cycle_balances::open(&manager),
            run_start_sample: None,
            neuron_page_buffer: None,
            proposal_page_buffer: None,
        }
    }

    pub fn init(args: InitContractArgs, time: TimestampMillis, initial_cycles: u128) -> Self {
        let mut model = Self::open();
        model.init_args.set(CBor(Some(args)));
        model.storage.set(CBor(StorageModel {
            initial_cycles,
            state: StorageState::WaitingActivation,
        }));
        model.append_event(time, StorageEvent::Initialized { initial_cycles });
        model
    }

    pub fn get_init_args(&self) -> &InitContractArgs {
        self.init_args
            .get()
            .0
            .as_ref()
            .expect("Contract is not initialized")
    }

    pub fn replace_certificate(
        &mut self,
        certificate: common_contract_api::SignedContractCertificate,
    ) {
        let mut args = self.get_init_args().clone();
        args.certificate = certificate;
        self.init_args.set(CBor(Some(args)));
    }

    pub fn get_storage(&self) -> &StorageModel {
        &self.storage.get().0
    }

    pub fn get_owner(&self) -> Option<Principal> {
        match &self.get_storage().state {
            StorageState::WaitingActivation => None,
            StorageState::Activated(storage) => Some(storage.owner),
        }
    }

    pub fn lock_activation(&mut self, retry_at: TimestampMillis) -> Result<u64, TimestampMillis> {
        if let Some(lock) = &self.activation_lock {
            // retry_at is only an ABI hint: elapsed time never releases a live operation.
            return Err(lock.retry_at);
        }
        self.activation_sequence = self
            .activation_sequence
            .checked_add(1)
            .expect("Activation operation ID exhausted");
        let operation_id = self.activation_sequence;
        self.activation_lock = Some(ActivationLock {
            operation_id,
            retry_at,
        });
        Ok(operation_id)
    }

    pub fn owns_activation_lock(&self, operation_id: u64) -> bool {
        self.activation_lock
            .as_ref()
            .is_some_and(|lock| lock.operation_id == operation_id)
    }

    pub fn unlock_activation(&mut self, operation_id: u64) {
        if self.owns_activation_lock(operation_id) {
            self.activation_lock = None;
        }
    }

    pub fn activate(
        &mut self,
        owner: Principal,
        time: TimestampMillis,
        settings: &crate::components::Settings,
    ) {
        let adaptive = adaptive_runtime::AdaptiveRuntime::new(time, settings);
        let next_run_time = time
            .checked_add(settings.first_automatic_run_delay_millis)
            .expect("Cannot schedule the first run");
        let storage = ActivatedState {
            owner,
            activation_time: time,
            config: StorageConfig { fallback_vote: FallbackVote::No },
            schedule: AutomaticSchedule { next_run_time },
            adaptive,
            active_run_id: None,
            last_run_id: None,
            selection_version: 0,
        };
        // The first two appointments and activation are committed in one message.
        self.save_activated_storage(storage.clone());
        self.append_event(
            time,
            StorageEvent::ContractActivated {
                owner,
                fallback_vote: FallbackVote::No,
                next_run_time,
            },
        );
        self.record_adaptive_changes(time, &storage, &[], &[]);
    }

    pub fn authorized_storage(
        &self,
        caller: Principal,
    ) -> Result<&ActivatedState, GetStorageInformationError> {
        match &self.get_storage().state {
            StorageState::WaitingActivation => Err(GetStorageInformationError::NotActivated),
            StorageState::Activated(storage) if storage.owner == caller => Ok(storage),
            StorageState::Activated(_) => Err(GetStorageInformationError::NotOwner),
        }
    }

    pub fn get_activated_storage(&self) -> Option<&ActivatedState> {
        match &self.get_storage().state {
            StorageState::WaitingActivation => None,
            StorageState::Activated(storage) => Some(storage),
        }
    }

    pub fn set_fallback_vote(
        &mut self,
        caller: Principal,
        time: TimestampMillis,
        fallback_vote: FallbackVote,
    ) -> Result<(), SetFallbackVoteError> {
        let mut storage = self.authorized_storage(caller)?.clone();
        if storage.active_run_id.is_some() {
            return Err(SetFallbackVoteError::AlreadyRunning);
        }
        if storage.config.fallback_vote == fallback_vote {
            return Ok(());
        }
        let previous_fallback_vote = storage.config.fallback_vote;
        storage.config.fallback_vote = fallback_vote;
        // Keep config and its version event atomic with respect to run start and snapshots.
        self.save_activated_storage(storage);
        self.append_event(
            time,
            StorageEvent::FallbackVoteChanged {
                previous_fallback_vote,
                fallback_vote,
            },
        );
        Ok(())
    }

    pub fn build_activated_snapshot(
        &self,
        caller: Principal,
        now: TimestampMillis,
    ) -> Result<ActivatedStorage, GetStorageInformationError> {
        let storage = self.authorized_storage(caller)?;
        let active = storage
            .active_run_id
            .map(|id| self.runs.get(id).expect("Missing active run"));
        let last = storage
            .last_run_id
            .map(|id| self.runs.get(id).expect("Missing last run"));
        let next_processing = match &active {
            Some(card) => {
                let running = self.processing_timer.as_ref().is_some_and(|timer| {
                    timer.signal.get() == processing::ProcessingState::Running
                });
                if running {
                    None
                } else {
                    card.work.as_ref().map(|work| work.wake_at)
                }
            }
            None => Some(storage.schedule.next_run_time),
        };
        Ok(ActivatedStorage {
            owner: storage.owner,
            connected_count: self.connected.len(),
            blocked_count: self.blocked.len(),
            run_statistics: self.runs.run_statistics(),
            activation_time: storage.activation_time,
            config: storage.config.clone(),
            schedule: storage.schedule.clone(),
            run: active.as_ref().map(|card| {
                card.active_snapshot(
                    now,
                    self.runs.load_results(card),
                    self.runs.action_results(card),
                )
                .expect("Closed active run")
            }),
            last_run: last.as_ref().map(|card| {
                card.finished_snapshot(
                    self.runs.load_results(card),
                    self.runs.action_results(card),
                    self.runs.processing_error(card),
                )
                .expect("Unfinished last run")
            }),
            schedule_processing: next_processing.map(|time| {
                common_canister_types::DelayedTimestampMillis {
                    time,
                    delay: time.saturating_sub(now),
                }
            }),
        })
    }

    pub fn get_active_run(&self) -> Option<RunCard> {
        self.get_activated_storage()?
            .active_run_id
            .map(|id| self.runs.get(id).expect("Missing active run"))
    }

    pub fn begin_run(
        &mut self,
        time: TimestampMillis,
        origin: RunOrigin,
        settings: &crate::components::Settings,
    ) -> Result<RunCheckpoint, RunUpdateError> {
        self.begin_run_with_roles(time, origin, settings, None)
    }

    pub(crate) fn begin_run_with_roles(
        &mut self,
        time: TimestampMillis,
        origin: RunOrigin,
        settings: &crate::components::Settings,
        due: Option<adaptive_schedule::delivery::Due>,
    ) -> Result<RunCheckpoint, RunUpdateError> {
        let mut storage = self
            .get_activated_storage()
            .ok_or(RunUpdateError::NotActivated)?
            .clone();
        if storage.active_run_id.is_some()
            || self
                .processing_timer
                .as_ref()
                .is_some_and(|timer| timer.signal.get() == processing::ProcessingState::Running)
        {
            return Err(RunUpdateError::AlreadyRunning);
        }
        if let Some(previous_run_id) = storage.last_run_id {
            self.skip_cycle_balance_finish_sample(previous_run_id);
        }
        self.run_start_sample = None;
        let run_id = self.runs.next_run_id();
        let before = self.adaptive_appointments(&storage);
        let scheduled_time = match origin {
            RunOrigin::Manual => None,
            RunOrigin::Timer => Some(
                due.and_then(adaptive_runtime::first_slot)
                    .expect("Automatic run requires an accepted registration")
                    .original_due,
            ),
        };
        let connected_count = self.connected.len();
        let parameters = run_parameters(settings, storage.config.fallback_vote, storage.adaptive.run_parameters(due));
        storage.adaptive.start(run_id, due);
        self.publish_adaptive(&mut storage);
        let (heap_bytes, stable_memory_bytes) = memory_sizes();
        let started_event_id = self.append_event(
            time,
            StorageEvent::RunStarted {
                run_id,
                origin,
                scheduled_time,
                connected_count,
                parameters,
                heap_bytes,
                stable_memory_bytes,
            },
        );
        self.runs.insert(RunCard {
            identity: RunIdentity {
                id: run_id,
                origin,
                started_at: time,
            },
            started_event_id,
            first_connected_id: self.connected.keys().next(),
            scheduled_time,
            rules_event_id: None,
            fallback_vote: storage.config.fallback_vote,
            fallback_window_millis: settings.fallback_window_millis,
            refresh_window_permyriad: settings.refresh_window_permyriad,
            counts: run_data::RecordCounts {
                connected_count,
                ..Default::default()
            },
            neurons: Default::default(),
            proposals: Default::default(),
            proposal_pages_completed_at: None,
            voting_power_rules: Default::default(),
            voting: run_data::PartProgress {
                no_actions_required: connected_count == 0,
                ..Default::default()
            },
            refresh: run_data::PartProgress {
                no_actions_required: connected_count == 0,
                ..Default::default()
            },
            processor_issue: None,
            finished: None,
            work: Some(RunWork {
                revision: 0,
                position: RunPosition::FindProposals(ProposalLoadWork::new(
                    settings.proposals_page_size,
                )),
                execution: WorkExecution::Running,
                wake_at: time,
                pending_actions: Vec::new(),
            }),
        });
        storage.active_run_id = Some(run_id);
        self.save_activated_storage(storage.clone());
        let consumed = if let Some(due) = due {
            storage.adaptive.record_start(
                self, time, storage.schedule.next_run_time, &before, due, (run_id, started_event_id),
            );
            [due.ordinary, due.backup, due.missed_ordinary]
        } else {
            [None; 3]
        };
        self.record_adaptive_changes(time, &storage, &before, &consumed);
        Ok(RunCheckpoint {
            run_id,
            revision: 0,
        })
    }

    pub fn update_run(
        &mut self,
        time: TimestampMillis,
        checkpoint: RunCheckpoint,
        update: impl FnOnce(&mut RunUpdate<'_>),
    ) -> Result<RunCheckpoint, RunUpdateError> {
        self.require_active_run(checkpoint)?;
        self.runs.update(time, &self.events, checkpoint, update)
    }

    pub fn finish_run(
        &mut self,
        time: TimestampMillis,
        checkpoint: RunCheckpoint,
        termination_reason: Option<RunTerminationReason>,
    ) -> Result<(), RunUpdateError> {
        self.require_active_run(checkpoint)?;
        let mut storage = self
            .get_activated_storage()
            .expect("Contract is not activated")
            .clone();
        let mut card = self.runs.checked_card(checkpoint)?;
        let before = self.adaptive_appointments(&storage);
        storage.adaptive.finish(checkpoint.run_id, card.schedule_summary(), time);
        self.publish_adaptive(&mut storage);
        let processing_error = self.runs.processing_error(&card);
        let finish = card.finish_result(time, termination_reason, processing_error);
        let issue_event_id = card
            .processor_issue
            .and_then(|id| self.runs.get_issue_event(checkpoint.run_id, id));
        let unfinished_page = card
            .work
            .as_ref()
            .and_then(|work| match &work.position {
                run_data::RunPosition::FindNeurons(work) => work.request,
                run_data::RunPosition::FindProposals(work) => work.request,
                _ => None,
            })
            .and_then(|request| self.runs.get_request(checkpoint.run_id, request.request_id))
            .and_then(|request| request.events.page)
            .filter(|page| !page.complete);
        let pending_attempts = card.work.as_ref().map(|work| {
            let read = match &work.position {
                RunPosition::FindNeurons(work) => work.request,
                RunPosition::FindProposals(work) => work.request,
                RunPosition::LoadVotingPowerRules { request, .. } => *request,
                _ => None,
            };
            let retry = self
                .get_action_retry(checkpoint.run_id)
                .map(|(_, request_id, attempt)| run_data::RequestAttempt {
                    request_id,
                    attempt,
                });
            let ready = self
                .get_ready_action(checkpoint.run_id)
                .and_then(|(_, request_id)| {
                    let row = self.runs.get_request(checkpoint.run_id, request_id)?;
                    let attempt = match row.state {
                        run_data::RequestState::Prepared => 1,
                        run_data::RequestState::WaitingRetry { next_attempt, .. } => next_attempt,
                        _ => return None,
                    };
                    Some(run_data::RequestAttempt {
                        request_id,
                        attempt,
                    })
                });
            read.into_iter()
                .chain(work.pending_actions.iter().copied())
                .chain(retry)
                .chain(ready)
                .map(|request| {
                    let row = self.runs.get_request(checkpoint.run_id, request.request_id);
                    contract_canister_api::types::events::PendingRunAttempt {
                        request_id: request.request_id,
                        attempt: request.attempt,
                        last_event_id: row
                            .as_ref()
                            .and_then(|row| row.events.last_attempt_event_id()),
                        request_origin: row.and_then(|row| row.events.origin),
                    }
                })
                .collect()
        });
        let run_started_event_id = card.started_event_id;
        let outcome = run_outcome(&finish.outcome);
        let last_step = finish.last_step.clone();
        let counts = card.counts.snapshot();
        let voting = card.voting.totals();
        let refresh = card.refresh.totals();
        let evicted = self.runs.finish(card, finish);
        storage.active_run_id = None;
        storage.last_run_id = Some(checkpoint.run_id);
        self.neuron_page_buffer = None;
        self.proposal_page_buffer = None;
        let (heap_bytes, stable_memory_bytes) = memory_sizes();
        let run_finished_event_id = self.append_event(
            time,
            StorageEvent::RunFinished {
                run_id: checkpoint.run_id,
                run_started_event_id,
                revision: checkpoint.revision,
                outcome,
                termination_reason,
                issue_event_id,
                last_step,
                unfinished_page,
                pending_attempts,
                counts,
                voting,
                refresh,
                heap_bytes,
                stable_memory_bytes,
            },
        );
        if let Some(evicted) = evicted {
            let event_count = self.events.hide_run_stream(evicted.run_id);
            self.runs.enqueue_evicted(evicted, event_count);
        }
        self.enqueue_run_cycle_balances(
            checkpoint.run_id,
            run_finished_event_id,
            termination_reason.is_none(),
        );
        self.save_activated_storage(storage.clone());
        self.record_adaptive_changes(time, &storage, &before, &[]);
        Ok(())
    }

    pub fn interrupt_run(
        &mut self,
        time: TimestampMillis,
        checkpoint: RunCheckpoint,
        error: ProcessingError,
        max_message_bytes: usize,
    ) -> Result<(), RunUpdateError> {
        let issue = run_data::RunIssue {
            time: error.time,
            scope: run_data::IssueScope::Processor,
            source_attempt: None,
            reject_code: None,
            governance_error_type: None,
            message: error.message,
            truncated: false,
        };
        let next = self.update_run(time, checkpoint, |update| {
            let issue_id = update.append_run_issue(issue, max_message_bytes);
            update.set_processor_issue(issue_id);
        })?;
        self.finish_run(time, next, None)
    }

    pub fn terminate_run_before_upgrade(&mut self, time: TimestampMillis) {
        if let Some(card) = self.get_active_run() {
            self.finish_run(
                time,
                card.checkpoint().expect("Closed active run"),
                Some(RunTerminationReason::Upgrade),
            )
            .expect("Failed to finalize active run before upgrade");
        }
    }

    pub fn record_installation_memory(&self, time: TimestampMillis) {
        let (heap_bytes, stable_memory_bytes) = memory_sizes();
        self.append_event(
            time,
            StorageEvent::InstallationMemoryRecorded {
                heap_bytes,
                stable_memory_bytes,
            },
        );
    }

    pub fn record_ignored_reply(
        &mut self,
        time: u64,
        run_id: u64,
        request: run_data::RequestAttempt,
        reason: contract_canister_api::types::events::IgnoredReplyReason,
    ) {
        if self.runs.is_evicted(run_id) {
            return;
        }
        let Some(row) = self.runs.get_request(run_id, request.request_id) else {
            return;
        };
        let attempt_event_id = row
            .events
            .last_attempt
            .filter(|event| {
                event.attempt == request.attempt && event.kind != AttemptEventKind::NotSent
            })
            .map(|event| event.id);
        self.append_event(
            time,
            StorageEvent::ReplyIgnored {
                run_id,
                request_id: request.request_id,
                attempt: request.attempt,
                attempt_event_id,
                reason,
            },
        );
    }

    pub fn get_run_request(&self, run_id: u64, request_id: u64) -> Option<RequestRecord> {
        self.runs.get_request(run_id, request_id)
    }

    pub fn get_read_request_parameters(
        &self,
        run_id: u64,
        request_id: u64,
    ) -> Option<contract_canister_api::types::events::ReadRequestParameters> {
        let row = self.runs.get_request(run_id, request_id)?;
        row.read_preparation(run_id, request_id)
            .ok()
            .map(|prepared| prepared.parameters.clone())
    }

    pub fn get_run_issue_event(&self, run_id: u64, issue_id: u64) -> Option<EventId> {
        self.runs.get_issue_event(run_id, issue_id)
    }

    pub fn get_run_neuron(&self, run_id: u64, neuron_id: u64) -> Option<NeuronRecord> {
        self.runs.get_neuron(run_id, neuron_id)
    }

    pub fn get_run_neuron_source(
        &self,
        run_id: u64,
        neuron_id: u64,
    ) -> Option<contract_canister_api::types::events::EventEntryRef> {
        self.runs.get_neuron_source(run_id, neuron_id)
    }

    pub fn get_run_proposal(
        &self,
        run_id: u64,
        proposal_id: u64,
    ) -> Option<run_data::ProposalRecord> {
        self.runs.get_proposal(run_id, proposal_id)
    }

    pub fn get_run_proposal_source(
        &self,
        run_id: u64,
        proposal_id: u64,
    ) -> Option<contract_canister_api::types::events::EventEntryRef> {
        self.runs.get_proposal_source(run_id, proposal_id)
    }

    #[cfg(test)]
    pub fn get_run_ballot_source(
        &self,
        run_id: u64,
        proposal_id: u64,
        neuron_id: u64,
    ) -> Option<contract_canister_api::types::events::EventEntryRef> {
        self.runs.get_ballot_source(run_id, proposal_id, neuron_id)
    }

    pub fn get_run_ballot(
        &self,
        run_id: u64,
        proposal_id: u64,
        neuron_id: u64,
    ) -> Option<run_data::BallotRecord> {
        self.runs.get_ballot(run_id, proposal_id, neuron_id)
    }

    pub fn get_proposal_problem_inputs(
        &self,
        run_id: u64,
        after: Option<u64>,
        max_records: usize,
        max_bytes: usize,
    ) -> Vec<(u64, run_data::ProposalRecord)> {
        self.runs
            .proposal_problem_inputs(run_id, after, max_records, max_bytes)
    }

    pub fn get_ballot_problem_inputs(
        &self,
        run_id: u64,
        after: Option<(u64, u64)>,
        max_records: usize,
        max_bytes: usize,
    ) -> Vec<((u64, u64), run_data::BallotRecord)> {
        self.runs
            .ballot_problem_inputs(run_id, after, max_records, max_bytes)
    }

    pub fn get_ready_action(&self, run_id: u64) -> Option<(run_data::ActionPriority, u64)> {
        self.runs.next_ready_action(run_id)
    }

    pub fn get_action_retry(&self, run_id: u64) -> Option<(TimestampMillis, u64, u64)> {
        self.runs.next_action_retry(run_id)
    }

    pub fn get_run_issue(&self, run_id: u64, issue_id: u64) -> Option<run_data::RunIssue> {
        self.runs.get_issue(run_id, issue_id)
    }

    pub fn get_vote_inputs(
        &self,
        run_id: u64,
        after: Option<(u64, u64)>,
        max_records: usize,
        max_bytes: usize,
    ) -> Vec<runs::VoteInput> {
        self.runs.vote_inputs(run_id, after, max_records, max_bytes)
    }

    pub fn connected_ids_after(&self, after: Option<u64>, limit: usize) -> Vec<u64> {
        use std::ops::Bound::{Excluded, Unbounded};

        self.connected
            .range((after.map_or(Unbounded, Excluded), Unbounded))
            .take(limit)
            .map(|entry| *entry.key())
            .collect()
    }

    pub fn get_refresh_inputs(
        &self,
        run_id: u64,
        after: Option<u64>,
        max_records: usize,
        max_bytes: usize,
    ) -> Vec<(u64, EventId, Option<NeuronRecord>)> {
        use std::ops::Bound::{Excluded, Unbounded};

        // Selection changes are locked until the active run finishes.
        let selected = self
            .connected
            .range((after.map_or(Unbounded, Excluded), Unbounded))
            .map(|entry| (*entry.key(), entry.value()));
        self.runs
            .refresh_inputs(run_id, selected, max_records, max_bytes)
    }

    pub fn get_proposal_page_buffer(&self) -> Option<std::rc::Rc<BufferedProposalPage>> {
        self.proposal_page_buffer.clone()
    }

    pub fn set_proposal_page_buffer(&mut self, buffer: Option<BufferedProposalPage>) {
        self.proposal_page_buffer = buffer.map(std::rc::Rc::new);
    }

    pub fn get_neuron_page_buffer(&self) -> Option<std::rc::Rc<BufferedNeuronPage>> {
        self.neuron_page_buffer.clone()
    }

    pub fn set_neuron_page_buffer(&mut self, buffer: Option<BufferedNeuronPage>) {
        // Only one bounded response is pending. Applied rows are already in their permanent tables.
        // An upgrade terminates the run, so unused response data never needs migration.
        self.neuron_page_buffer = buffer.map(std::rc::Rc::new);
    }

    fn require_active_run(&self, checkpoint: RunCheckpoint) -> Result<(), RunUpdateError> {
        let active_id = self
            .get_activated_storage()
            .and_then(|storage| storage.active_run_id);
        if active_id != Some(checkpoint.run_id) {
            return Err(RunUpdateError::StaleCheckpoint);
        }
        Ok(())
    }

    fn save_activated_storage(&mut self, storage: ActivatedState) {
        self.storage.set(CBor(StorageModel {
            initial_cycles: self.get_storage().initial_cycles,
            state: StorageState::Activated(storage),
        }));
    }

    pub fn record_completed_upgrade(&self, time: TimestampMillis) {
        self.append_event(
            time,
            StorageEvent::ContractUpgraded {
                version: env!("CARGO_PKG_VERSION").to_owned(),
            },
        );
    }

    fn append_event(&self, time: TimestampMillis, event: StorageEvent) -> EventId {
        append_storage_event(&self.events, time, event)
    }

    pub fn get_processing_timer(&self) -> Option<&ProcessingTimer> {
        self.processing_timer.as_ref()
    }

    pub fn take_processing_timer(&mut self) -> Option<ProcessingTimer> {
        self.processing_timer.take()
    }

    pub fn set_processing_timer(&mut self, timer: ProcessingTimer) {
        self.processing_timer = Some(timer);
    }

    pub fn get_health_timer(&self) -> Option<TimerId> {
        self.health_timer
    }

    pub fn set_health_timer(&mut self, timer: Option<TimerId>) {
        self.health_timer = timer;
    }

    pub fn events_len(&self) -> u64 {
        self.events.len()
    }

    pub fn event_update_version(&self) -> u64 {
        self.events.update_version()
    }

    pub fn get_runs(&self) -> &RunsStorage {
        &self.runs
    }

    pub fn record_cycles_shortage(
        &self,
        time: TimestampMillis,
        operation: &str,
        request: Option<(u64, u64)>,
    ) {
        if request.is_some_and(|(run_id, _)| self.runs.is_evicted(run_id)) {
            return;
        }
        let cause_event_id = request.and_then(|(run_id, request_id)| {
            let issue_id = self.runs.get_request(run_id, request_id)?.last_issue?;
            self.runs.get_issue_event(run_id, issue_id)
        });
        self.append_event(
            time,
            StorageEvent::CyclesShortage {
                operation: operation.to_owned(),
                run_id: request.map(|(run_id, _)| run_id),
                request_id: request.map(|(_, request_id)| request_id),
                cause_event_id,
            },
        );
    }

    #[cfg(test)]
    pub fn get_event(&self, id: EventId) -> Option<IdentifiedStorageEvent> {
        self.events.get(id)
    }

    pub fn get_events(&self, start: u64, count: u64) -> Vec<IdentifiedStorageEvent> {
        self.get_events_with_order(start, count, SortingOrder::Descending)
    }

    pub fn get_events_with_order(
        &self,
        start: u64,
        count: u64,
        order: SortingOrder,
    ) -> Vec<IdentifiedStorageEvent> {
        self.events.page(start, count, order)
    }
}
