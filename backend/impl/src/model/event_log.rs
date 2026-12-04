use std::{borrow::Cow, cell::RefCell, cmp::Reverse, collections::BinaryHeap, mem::size_of};

use common_canister_types::{SortingOrder, TimestampMillis, Timestamped};
use contract_canister_api::{
    get_storage_events::{IdentifiedStorageEvent, StorageEvent},
    types::{events::EventId, storage::RunId},
};
use ic_stable_structures::{
    memory_manager::{MemoryId, MemoryManager},
    Memory, StableBTreeMap, StableCell, Storable,
};

use super::{
    cleanup::{CleanupBudget, CleanupStep},
    CompactCbor, RM, VM,
};

mod snapshot;

const LEGACY_LOG_INDEX_MEMORY_ID: u8 = 0;
const LEGACY_LOG_DATA_MEMORY_ID: u8 = 1;
const EVENT_BYTES_MEMORY_ID: u8 = 21;
const STREAM_POSITIONS_MEMORY_ID: u8 = 22;
const STREAM_LENGTHS_MEMORY_ID: u8 = 23;
const EVENT_COUNTERS_MEMORY_ID: u8 = 24;

// Run IDs start at one. Zero identifies the shared stream.
const SHARED_STREAM: RunId = 0;

pub(super) struct EventLog(RefCell<EventStorage>);

struct EventStorage {
    events: StableBTreeMap<EventId, Vec<u8>, VM>,
    positions: StableBTreeMap<(RunId, u64), EventId, VM>,
    // Only visible streams participate in Event queries. Cleanup retains the removed length.
    stream_lengths: StableBTreeMap<RunId, u64, VM>,
    // Next EventId, visible count and StorageInformation version.
    counters: StableCell<(EventId, u64, u64), VM>,
}

impl EventLog {
    pub(super) fn open(manager: &MemoryManager<RM>) -> Self {
        let memory = |id| manager.get(MemoryId::new(id));
        assert!(
            memory(LEGACY_LOG_INDEX_MEMORY_ID).size() == 0
                && memory(LEGACY_LOG_DATA_MEMORY_ID).size() == 0,
            "This event storage schema requires a clean installation"
        );
        Self(RefCell::new(EventStorage {
            events: StableBTreeMap::init(memory(EVENT_BYTES_MEMORY_ID)),
            positions: StableBTreeMap::init(memory(STREAM_POSITIONS_MEMORY_ID)),
            stream_lengths: StableBTreeMap::init(memory(STREAM_LENGTHS_MEMORY_ID)),
            counters: StableCell::init(memory(EVENT_COUNTERS_MEMORY_ID), (0, 0, 0)),
        }))
    }

    pub(super) fn append(&self, time: TimestampMillis, event: StorageEvent) -> EventId {
        let stream = event_run(&event).map_or(SHARED_STREAM, |run| {
            assert_ne!(run, SHARED_STREAM, "Invalid event RunId");
            run
        });
        let bytes = CompactCbor(Timestamped::new(time, event)).into_bytes();
        let mut storage = self.0.borrow_mut();
        let (id, visible, version) = *storage.counters.get();
        let position = storage.stream_lengths.get(&stream).unwrap_or(0);
        let counters = (
            id.checked_add(1).expect("Event ID exhausted"),
            visible.checked_add(1).expect("Visible event count exhausted"),
            version.checked_add(1).expect("Event version exhausted"),
        );
        let length = position.checked_add(1).expect("Event stream exhausted");

        // Any failure traps the whole message, including the caller's state changes.
        assert!(
            storage.events.insert(id, bytes).is_none(),
            "Duplicate event ID"
        );
        assert!(
            storage.positions.insert((stream, position), id).is_none(),
            "Duplicate event stream position"
        );
        storage.stream_lengths.insert(stream, length);
        storage.counters.set(counters);
        id
    }

    pub(super) fn hide_run_stream(&self, run_id: RunId) -> u64 {
        assert_ne!(run_id, SHARED_STREAM, "Cannot hide the shared event stream");
        let mut storage = self.0.borrow_mut();
        let length = storage
            .stream_lengths
            .remove(&run_id)
            .expect("Missing visible event stream for evicted run");
        let (next_id, visible, version) = *storage.counters.get();
        storage.counters.set((
            next_id,
            visible.checked_sub(length).expect("Invalid visible event count"),
            version,
        ));
        length
    }

    pub(super) fn cleanup_event(
        &self,
        run_id: RunId,
        position: u64,
        budget: &mut CleanupBudget,
    ) -> CleanupStep {
        assert_ne!(
            run_id, SHARED_STREAM,
            "Cannot clean up the shared event stream"
        );
        let mut storage = self.0.borrow_mut();
        assert!(
            !storage.stream_lengths.contains_key(&run_id),
            "Cannot clean up a visible event stream"
        );
        let key = (run_id, position);
        let id = storage
            .positions
            .get(&key)
            .expect("Missing evicted event position");
        let payload_len = storage
            .events
            .get(&id)
            .expect("Missing evicted event payload")
            .len();
        // Count the serialized position key, indexed EventId and payload key.
        let index_bytes = size_of::<RunId>() + size_of::<u64>() + 2 * size_of::<EventId>();
        if !budget.consume(2, (payload_len + index_bytes) as u64) {
            return CleanupStep::OutOfBudget;
        }
        assert!(
            storage.events.remove(&id).is_some(),
            "Missing evicted event payload"
        );
        assert_eq!(storage.positions.remove(&key), Some(id));
        CleanupStep::Worked
    }

    pub(super) fn len(&self) -> u64 {
        self.0.borrow().counters.get().1
    }

    pub(super) fn update_version(&self) -> u64 {
        self.0.borrow().counters.get().2
    }

    #[cfg(test)]
    pub(super) fn get(&self, id: EventId) -> Option<IdentifiedStorageEvent> {
        self.0
            .borrow()
            .events
            .get(&id)
            .map(|bytes| decode_event(id, bytes))
    }

    pub(super) fn page(
        &self,
        start: u64,
        count: u64,
        order: SortingOrder,
    ) -> Vec<IdentifiedStorageEvent> {
        let storage = self.0.borrow();
        let (next_id, visible, _) = *storage.counters.get();
        let count = count.min(visible.saturating_sub(start));
        if count == 0 {
            return Vec::new();
        }
        let descending = order == SortingOrder::Descending;
        let rank = if descending {
            visible - start - count
        } else {
            start
        };
        // With no gaps, global rank equals EventId even with an unbounded
        // number of completed runs in the profile without eviction.
        let mut page: Vec<_> = if next_id == visible {
            storage
                .events
                .range(rank..rank + count)
                .map(|entry| decode_event(*entry.key(), entry.value()))
                .collect()
        } else {
            let streams: Vec<_> = storage
                .stream_lengths
                .iter()
                .map(|entry| entry.into_pair())
                .collect();
            storage
                .ranked_positions(&streams, rank, count, next_id)
                .into_iter()
                .map(|(id, _, _)| {
                    let bytes = storage.events.get(&id).expect("Missing event payload");
                    decode_event(id, bytes)
                })
                .collect()
        };
        if descending {
            page.reverse();
        }
        page
    }
}

impl EventStorage {
    fn position_id(&self, stream: RunId, position: u64) -> EventId {
        self.positions
            .get(&(stream, position))
            .expect("Missing event stream position")
    }

    fn lower_bound(&self, stream: RunId, length: u64, id: EventId) -> u64 {
        let (mut low, mut high) = (0, length);
        while low < high {
            let middle = low + (high - low) / 2;
            if self.position_id(stream, middle) < id {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    // Callers provide visible stream prefixes and a range within their combined length.
    fn ranked_positions(
        &self,
        streams: &[(RunId, u64)],
        rank: u64,
        count: u64,
        next_id: EventId,
    ) -> Vec<(EventId, RunId, u64)> {
        if count == 0 {
            return Vec::new();
        }
        // Sum the ranks in all streams to find the first ID on this page,
        // then merge stream suffixes. The payload table is not needed for either step.
        let (mut low, mut high) = (0, next_id);
        while low < high {
            let middle = low + (high - low) / 2;
            let seen: u64 = streams
                .iter()
                .map(|&(stream, length)| self.lower_bound(stream, length, middle + 1))
                .sum();
            if seen <= rank {
                low = middle + 1;
            } else {
                high = middle;
            }
        }

        let mut heap = BinaryHeap::with_capacity(streams.len());
        for &(stream, length) in streams {
            let position = self.lower_bound(stream, length, low);
            if position < length {
                heap.push(Reverse((
                    self.position_id(stream, position),
                    stream,
                    position,
                    length,
                )));
            }
        }
        let mut positions = Vec::new();
        for _ in 0..count {
            let Reverse((id, stream, position, length)) =
                heap.pop().expect("Event page is truncated");
            positions.push((id, stream, position));
            let next = position + 1;
            if next < length {
                heap.push(Reverse((self.position_id(stream, next), stream, next, length)));
            }
        }
        positions
    }
}

fn decode_event(id: EventId, bytes: Vec<u8>) -> IdentifiedStorageEvent {
    let CompactCbor(event) = CompactCbor::<Timestamped<StorageEvent>>::from_bytes(Cow::Owned(bytes));
    IdentifiedStorageEvent {
        id,
        time: event.timestamp,
        event: event.value,
    }
}

fn event_run(event: &StorageEvent) -> Option<RunId> {
    match event {
        StorageEvent::Initialized { .. }
        | StorageEvent::InstallationMemoryRecorded { .. }
        | StorageEvent::ContractUpgraded { .. }
        | StorageEvent::ContractActivated { .. }
        | StorageEvent::NeuronSelectionChanged { .. }
        | StorageEvent::FallbackVoteChanged { .. } => None,
        StorageEvent::AutomaticRunProcessed { run_id, .. }
        | StorageEvent::CyclesShortage { run_id, .. } => *run_id,
        StorageEvent::RunStarted { run_id, .. }
        | StorageEvent::RunStateChanged { run_id, .. }
        | StorageEvent::CheckpointSaved { run_id, .. }
        | StorageEvent::RequestPrepared { run_id, .. }
        | StorageEvent::AttemptStarted { run_id, .. }
        | StorageEvent::AttemptFinished { run_id, .. }
        | StorageEvent::AttemptNotSent { run_id, .. }
        | StorageEvent::RunIssueRecorded { run_id, .. }
        | StorageEvent::NeuronsObserved { run_id, .. }
        | StorageEvent::ProposalsObserved { run_id, .. }
        | StorageEvent::PageRowsApplied { run_id, .. }
        | StorageEvent::PageApplied { run_id, .. }
        | StorageEvent::InputLoadFinished { run_id, .. }
        | StorageEvent::RulesResolved { run_id, .. }
        | StorageEvent::VoteDecisionsPrepared { run_id, .. }
        | StorageEvent::RefreshDecisionsPrepared { run_id, .. }
        | StorageEvent::InputPositionSaved { run_id, .. }
        | StorageEvent::InputPageReceived { run_id, .. }
        | StorageEvent::ActionRetriesReady { run_id, .. }
        | StorageEvent::ReplyIgnored { run_id, .. }
        | StorageEvent::RunFinished { run_id, .. }
        | StorageEvent::RunCycleBalancesRecorded { run_id, .. } => Some(*run_id),
    }
}
