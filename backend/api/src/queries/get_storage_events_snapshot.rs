use candid::CandidType;
use common_canister_types::TimestampMillis;
use serde::Deserialize;

use crate::{
    get_storage_events::StorageEvent,
    get_storage_information_query::GetStorageInformationError,
    types::{events::EventId, storage::RunId},
};

pub type Args = StorageEventsSnapshotArgs;
pub type Response = StorageEventsSnapshotResponse;

#[derive(CandidType, Deserialize, Debug)]
pub enum StorageEventsSnapshotArgs {
    Begin {
        count: u64,
    },
    Page {
        snapshot: StorageEventsSnapshot,
        start: u64,
        count: u64,
    },
    Stream {
        snapshot: StorageEventsSnapshot,
        stream: RunId,
        start: u64,
        count: u64,
    },
}

#[derive(CandidType, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct StorageEventsSnapshot {
    pub id: Vec<u8>,
    pub version: u64,
    pub next_event_id: EventId,
    pub total_count: u64,
    pub streams: Vec<SnapshotEventStream>,
}

#[derive(CandidType, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotEventStream {
    /// Zero identifies the shared stream.
    pub stream: RunId,
    pub event_count: u64,
    pub last_event_id: EventId,
}

#[derive(CandidType, Deserialize, Debug)]
pub struct SnapshotEventRow {
    pub id: EventId,
    pub time: TimestampMillis,
    pub event: StorageEvent,
    pub stream: RunId,
    pub position: u64,
    /// Present only on a page in the original snapshot's global order.
    pub snapshot_position: Option<u64>,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum StorageEventsSnapshotResponse {
    Started {
        snapshot: StorageEventsSnapshot,
        events: Vec<SnapshotEventRow>,
    },
    Page {
        snapshot_id: Vec<u8>,
        events: Vec<SnapshotEventRow>,
    },
    StreamPage {
        snapshot_id: Vec<u8>,
        stream: RunId,
        events: Vec<SnapshotEventRow>,
    },
    ReplicaBehind,
    Evicted {
        snapshot_id: Vec<u8>,
        streams: Vec<RunId>,
    },
    Err(StorageEventsSnapshotError),
}

#[derive(CandidType, Deserialize, Debug, PartialEq, Eq)]
pub enum StorageEventsSnapshotError {
    NotActivated,
    NotOwner,
    InvalidSnapshot,
    InvalidRange,
    InvalidStream,
    SnapshotTooLarge,
    ResponseTooLarge,
}

impl From<GetStorageInformationError> for StorageEventsSnapshotError {
    fn from(error: GetStorageInformationError) -> Self {
        match error {
            GetStorageInformationError::NotActivated => Self::NotActivated,
            GetStorageInformationError::NotOwner => Self::NotOwner,
        }
    }
}
