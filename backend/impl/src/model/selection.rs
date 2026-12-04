use std::ops::Bound::{Excluded, Unbounded};

use candid::Principal;
use common_canister_types::TimestampMillis;
use contract_canister_api::{
    get_neuron_ids::{GetNeuronIdsArgs, NeuronSelectionList, NeuronSelectionPage},
    get_neuron_properties::{GetNeuronPropertiesArgs, GetNeuronPropertiesError},
    get_storage_events::StorageEvent,
    get_storage_information_query::GetStorageInformationError,
    types::events::EventId,
    types::neuron_selection::{
        BulkNeuronSelectionError, ChangeNeuronSelectionArgs, ChangeNeuronSelectionError,
        NeuronSelectionAction,
    },
};
use ic_stable_structures::{StableBTreeMap, Storable};

use super::{ActivatedState, ContractModel, VM};

const SELECTION_PAGE_SIZE: usize = 20;

pub(crate) enum BulkNeuronSelection {
    Connect(Vec<u64>),
    Disconnect,
    Unblock,
}

impl ContractModel {
    pub fn neuron_connect_event(&self, id: u64) -> Option<EventId> {
        self.connected.get(&id)
    }

    pub fn is_saved_neuron(&self, id: u64) -> bool {
        self.connected.contains_key(&id) || self.blocked.contains_key(&id)
    }

    pub fn change_neuron_selection(
        &mut self,
        caller: Principal,
        now: TimestampMillis,
        args: ChangeNeuronSelectionArgs,
        action: NeuronSelectionAction,
    ) -> Result<(), ChangeNeuronSelectionError> {
        let mut storage = self
            .selection_storage(caller, args.selection_version)?
            .clone();
        if !self.is_valid_selection_transition(args.neuron_id, action) {
            return Err(ChangeNeuronSelectionError::InvalidTransition);
        }

        storage.selection_version = self.apply_selection_transition(args.neuron_id, now, action);
        self.save_activated_storage(storage);
        Ok(())
    }

    pub(crate) fn change_neuron_selection_all(
        &mut self,
        caller: Principal,
        now: TimestampMillis,
        selection_version: u64,
        selection: BulkNeuronSelection,
        limit: u64,
    ) -> Result<(), BulkNeuronSelectionError> {
        let mut storage = self.selection_storage(caller, selection_version)?.clone();
        let (ids, action) = match selection {
            BulkNeuronSelection::Connect(mut ids) => {
                ids.sort_unstable();
                ids.dedup();
                check_bulk_limit(ids.len() as u64, limit)?;
                (ids, NeuronSelectionAction::Connect)
            }
            BulkNeuronSelection::Disconnect => {
                check_bulk_limit(self.connected.len(), limit)?;
                (
                    self.connected.keys().collect(),
                    NeuronSelectionAction::Disconnect,
                )
            }
            BulkNeuronSelection::Unblock => {
                check_bulk_limit(self.blocked.len(), limit)?;
                (
                    self.blocked.keys().collect(),
                    NeuronSelectionAction::Unblock,
                )
            }
        };
        // Verify every transition before writing the first event or membership change.
        if ids.is_empty()
            || ids
                .iter()
                .any(|&id| !self.is_valid_selection_transition(id, action))
        {
            return Err(BulkNeuronSelectionError::InvalidTransition);
        }

        for id in ids {
            storage.selection_version = self.apply_selection_transition(id, now, action);
        }
        self.save_activated_storage(storage);
        Ok(())
    }

    fn selection_storage(
        &self,
        caller: Principal,
        selection_version: u64,
    ) -> Result<&ActivatedState, ChangeNeuronSelectionError> {
        let storage = self.authorized_storage(caller)?;
        if storage.active_run_id.is_some() {
            return Err(ChangeNeuronSelectionError::AlreadyRunning);
        }
        if selection_version != storage.selection_version {
            return Err(ChangeNeuronSelectionError::StaleSelectionVersion);
        }
        Ok(storage)
    }

    fn is_valid_selection_transition(&self, id: u64, action: NeuronSelectionAction) -> bool {
        let connected = self.connected.contains_key(&id);
        let blocked = self.blocked.contains_key(&id);
        match action {
            NeuronSelectionAction::Connect | NeuronSelectionAction::Block => !connected && !blocked,
            NeuronSelectionAction::Disconnect => connected && !blocked,
            NeuronSelectionAction::Unblock => blocked && !connected,
        }
    }

    fn apply_selection_transition(
        &mut self,
        id: u64,
        now: TimestampMillis,
        action: NeuronSelectionAction,
    ) -> EventId {
        let event_id = self.append_event(
            now,
            StorageEvent::NeuronSelectionChanged {
                neuron_id: id,
                action,
            },
        );
        if matches!(
            action,
            NeuronSelectionAction::Connect | NeuronSelectionAction::Disconnect
        ) {
            let previous = self.connected.keys_range(..id).next_back();
            let next = self.connected.keys_range((Excluded(id), Unbounded)).next();
            let connecting = matches!(action, NeuronSelectionAction::Connect);
            self.runs
                .change_following_membership(id, previous, next, connecting);
        }
        match action {
            NeuronSelectionAction::Connect => {
                self.connected.insert(id, event_id);
            }
            NeuronSelectionAction::Block => {
                self.blocked.insert(id, ());
            }
            NeuronSelectionAction::Disconnect => {
                self.connected.remove(&id);
            }
            NeuronSelectionAction::Unblock => {
                self.blocked.remove(&id);
            }
        }
        event_id
    }

    pub fn authorize_neuron_properties(
        &self,
        caller: Principal,
        args: &GetNeuronPropertiesArgs,
    ) -> Result<(), GetNeuronPropertiesError> {
        let storage = self.authorized_storage(caller)?;
        if storage.selection_version != args.selection_version {
            return Err(GetNeuronPropertiesError::StaleSelectionVersion);
        }
        if args.neuron_ids.len() > SELECTION_PAGE_SIZE
            || args.neuron_ids.iter().enumerate().any(|(index, id)| {
                args.neuron_ids[..index].contains(id) || !self.is_saved_neuron(*id)
            })
        {
            return Err(GetNeuronPropertiesError::InvalidNeuronIds);
        }
        Ok(())
    }

    pub fn neuron_selection_page(
        &self,
        caller: Principal,
        args: GetNeuronIdsArgs,
    ) -> Result<NeuronSelectionPage, GetStorageInformationError> {
        let storage = self.authorized_storage(caller)?;
        let (neuron_ids, total_count) = match args.list {
            NeuronSelectionList::Connected => page(&self.connected, args.start),
            NeuronSelectionList::Blocked => page(&self.blocked, args.start),
        };
        Ok(NeuronSelectionPage {
            neuron_ids,
            total_count,
            selection_version: storage.selection_version,
        })
    }
}

fn check_bulk_limit(count: u64, limit: u64) -> Result<(), BulkNeuronSelectionError> {
    if count > limit {
        return Err(BulkNeuronSelectionError::TooManyNeurons { count, limit });
    }
    Ok(())
}

fn page<V: Storable>(table: &StableBTreeMap<u64, V, VM>, start: u64) -> (Vec<u64>, u64) {
    let total = table.len();
    if start >= total {
        return (Vec::new(), total);
    }
    let mut keys = table.keys();
    // Consume a u64 offset without narrowing it to wasm32 usize.
    for _ in 0..start {
        let _ = keys.next();
    }
    (keys.take(SELECTION_PAGE_SIZE).collect(), total)
}

#[cfg(test)]
mod tests;
