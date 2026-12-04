use std::mem::size_of;

use candid::Principal;
use common_canister_impl::handlers::ic_request::sha256::Sha256Algorithm;
use contract_canister_api::{
    get_storage_events::IdentifiedStorageEvent,
    get_storage_events_snapshot::{
        Args, Response, SnapshotEventRow, SnapshotEventStream, StorageEventsSnapshot,
        StorageEventsSnapshotError as Error,
    },
    types::{events::EventId, storage::RunId},
};

use super::{decode_event, event_run, EventStorage, SHARED_STREAM};
use crate::model::ContractModel;

// Each stream has three fixed-width nat64 fields. Leave space in the ingress
// envelope for the type table, snapshot fields, and the requested range.
const SNAPSHOT_STREAM_WIRE_BYTES: usize = 3 * size_of::<u64>();
const MAX_SNAPSHOT_STREAMS: usize = (2 * 1024 * 1024 - 4 * 1024) / SNAPSHOT_STREAM_WIRE_BYTES;
const SNAPSHOT_ID_DOMAIN: &[u8] = b"icp-neuron-autopilot/storage-events-snapshot/v1";

impl ContractModel {
    pub(crate) fn storage_events_snapshot(
        &self,
        args: Args,
        canister: Principal,
        max_page_size: u64,
    ) -> Response {
        let count = match &args {
            Args::Begin { count } | Args::Page { count, .. } | Args::Stream { count, .. } => *count,
        };
        if count == 0 || count > max_page_size {
            return Response::Err(Error::InvalidRange);
        }

        let result = match args {
            Args::Begin { count } => self.events.0.borrow().begin_snapshot(canister, count),
            Args::Page {
                snapshot,
                start,
                count,
            } => self.snapshot_page(snapshot, canister, start, count),
            Args::Stream {
                snapshot,
                stream,
                start,
                count,
            } => self.snapshot_stream_page(snapshot, canister, stream, start, count),
        };
        result.unwrap_or_else(|response| response)
    }

    fn snapshot_page(
        &self,
        snapshot: StorageEventsSnapshot,
        canister: Principal,
        start: u64,
        count: u64,
    ) -> Result<Response, Response> {
        if start > snapshot.total_count {
            return Err(Response::Err(Error::InvalidRange));
        }
        let storage = self.events.0.borrow();
        let hidden = storage.validate_snapshot(&snapshot, canister, |id| self.runs.is_evicted(id))?;
        if !hidden.is_empty() {
            // Once any prefix is hidden, its positions can be physically
            // gone. The surviving streams cannot reconstruct the original rank.
            return Ok(Response::Evicted {
                snapshot_id: snapshot.id,
                streams: hidden,
            });
        }
        let events = storage.read_snapshot_page(&snapshot, start, count)?;
        Ok(Response::Page {
            snapshot_id: snapshot.id,
            events,
        })
    }

    fn snapshot_stream_page(
        &self,
        snapshot: StorageEventsSnapshot,
        canister: Principal,
        stream: RunId,
        start: u64,
        count: u64,
    ) -> Result<Response, Response> {
        let storage = self.events.0.borrow();
        let hidden = storage.validate_snapshot(&snapshot, canister, |id| self.runs.is_evicted(id))?;
        let stream_index = snapshot
            .streams
            .binary_search_by_key(&stream, |bound| bound.stream)
            .map_err(|_| Response::Err(Error::InvalidStream))?;
        let bound = snapshot.streams[stream_index];
        if start > bound.event_count {
            return Err(Response::Err(Error::InvalidRange));
        }
        if hidden.binary_search(&stream).is_ok() {
            return Ok(Response::Evicted {
                snapshot_id: snapshot.id,
                streams: hidden,
            });
        }
        let end = start.saturating_add(count).min(bound.event_count);
        let events = (start..end)
            .map(|position| {
                let id = storage.position_id(stream, position);
                storage.snapshot_row(id, stream, position, None)
            })
            .collect();
        Ok(Response::StreamPage {
            snapshot_id: snapshot.id,
            stream,
            events,
        })
    }
}

impl EventStorage {
    fn begin_snapshot(&self, canister: Principal, count: u64) -> Result<Response, Response> {
        if self.stream_lengths.len() > MAX_SNAPSHOT_STREAMS as u64 {
            return Err(Response::Err(Error::SnapshotTooLarge));
        }
        let (next_event_id, total_count, version) = *self.counters.get();
        let streams = self
            .stream_lengths
            .iter()
            .map(|entry| {
                let (stream, event_count) = entry.into_pair();
                SnapshotEventStream {
                    stream,
                    event_count,
                    last_event_id: self.position_id(stream, event_count - 1),
                }
            })
            .collect();
        let mut snapshot = StorageEventsSnapshot {
            id: Vec::new(),
            version,
            next_event_id,
            total_count,
            streams,
        };
        snapshot.id = snapshot_id(&snapshot, canister).to_vec();
        let events = self.read_snapshot_page(&snapshot, 0, count)?;
        Ok(Response::Started { snapshot, events })
    }

    fn validate_snapshot(
        &self,
        snapshot: &StorageEventsSnapshot,
        canister: Principal,
        is_evicted: impl Fn(RunId) -> bool,
    ) -> Result<Vec<RunId>, Response> {
        if !valid_snapshot_shape(snapshot)
            || snapshot.id.as_slice() != snapshot_id(snapshot, canister).as_slice()
        {
            return Err(Response::Err(Error::InvalidSnapshot));
        }

        let (next_id, visible, version) = *self.counters.get();
        if version < snapshot.version || next_id < snapshot.next_event_id {
            return Err(Response::ReplicaBehind);
        }
        if version == snapshot.version
            && next_id == snapshot.next_event_id
            && visible != snapshot.total_count
        {
            return Err(Response::Err(Error::InvalidSnapshot));
        }

        let mut hidden = Vec::new();
        for bound in &snapshot.streams {
            if bound.stream != SHARED_STREAM && is_evicted(bound.stream) {
                hidden.push(bound.stream);
                continue;
            }
            let Some(length) = self.stream_lengths.get(&bound.stream) else {
                return Err(Response::Err(Error::InvalidSnapshot));
            };
            if length < bound.event_count
                || self.positions.get(&(bound.stream, bound.event_count - 1))
                    != Some(bound.last_event_id)
                || (length > bound.event_count
                    && self.position_id(bound.stream, bound.event_count) < snapshot.next_event_id)
            {
                return Err(Response::Err(Error::InvalidSnapshot));
            }
        }
        Ok(hidden)
    }

    fn read_snapshot_page(
        &self,
        snapshot: &StorageEventsSnapshot,
        start: u64,
        count: u64,
    ) -> Result<Vec<SnapshotEventRow>, Response> {
        let count = count.min(snapshot.total_count - start);
        if snapshot.total_count == snapshot.next_event_id {
            // In a dense snapshot EventId is its global position. Resolve
            // stream coordinates only for the requested events.
            return self
                .events
                .range(start..start + count)
                .map(|entry| {
                    let id = *entry.key();
                    let event = decode_event(id, entry.value());
                    let stream = event_run(&event.event).unwrap_or(SHARED_STREAM);
                    let bound = snapshot
                        .streams
                        .binary_search_by_key(&stream, |bound| bound.stream)
                        .map_err(|_| Response::Err(Error::InvalidSnapshot))?;
                    let position = self.lower_bound(stream, snapshot.streams[bound].event_count, id);
                    Ok(snapshot_row(event, stream, position, Some(id)))
                })
                .collect();
        }

        let streams: Vec<_> = snapshot
            .streams
            .iter()
            .map(|bound| (bound.stream, bound.event_count))
            .collect();
        Ok(self
            .ranked_positions(&streams, start, count, snapshot.next_event_id)
            .into_iter()
            .enumerate()
            .map(|(offset, (id, stream, position))| {
                self.snapshot_row(id, stream, position, Some(start + offset as u64))
            })
            .collect())
    }

    fn snapshot_row(
        &self,
        id: EventId,
        stream: RunId,
        position: u64,
        snapshot_position: Option<u64>,
    ) -> SnapshotEventRow {
        let bytes = self.events.get(&id).expect("Missing visible event payload");
        snapshot_row(decode_event(id, bytes), stream, position, snapshot_position)
    }
}

fn valid_snapshot_shape(snapshot: &StorageEventsSnapshot) -> bool {
    snapshot.streams.len() <= MAX_SNAPSHOT_STREAMS
        && snapshot.total_count <= snapshot.version
        && snapshot.version <= snapshot.next_event_id
        && snapshot
            .streams
            .windows(2)
            .all(|pair| pair[0].stream < pair[1].stream)
        && snapshot.streams.iter().try_fold(0u64, |total, bound| {
            if bound.event_count == 0
                || bound.last_event_id >= snapshot.next_event_id
                || bound.event_count - 1 > bound.last_event_id
            {
                return None;
            }
            total.checked_add(bound.event_count)
        }) == Some(snapshot.total_count)
}

fn snapshot_id(snapshot: &StorageEventsSnapshot, canister: Principal) -> [u8; 32] {
    // The digest identifies an immutable descriptor across replicas.
    // Authorization and live stable index checks protect reads independently.
    let mut hash = Sha256Algorithm::default();
    hash.update(SNAPSHOT_ID_DOMAIN);
    hash.update((canister.as_slice().len() as u64).to_be_bytes());
    hash.update(canister.as_slice());
    hash.update(snapshot.version.to_be_bytes());
    hash.update(snapshot.next_event_id.to_be_bytes());
    hash.update(snapshot.total_count.to_be_bytes());
    hash.update((snapshot.streams.len() as u64).to_be_bytes());
    for bound in &snapshot.streams {
        hash.update(bound.stream.to_be_bytes());
        hash.update(bound.event_count.to_be_bytes());
        hash.update(bound.last_event_id.to_be_bytes());
    }
    hash.finish()
}

fn snapshot_row(
    event: IdentifiedStorageEvent,
    stream: RunId,
    position: u64,
    snapshot_position: Option<u64>,
) -> SnapshotEventRow {
    SnapshotEventRow {
        id: event.id,
        time: event.time,
        event: event.event,
        stream,
        position,
        snapshot_position,
    }
}
