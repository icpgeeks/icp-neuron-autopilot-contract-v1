use ciborium::Value;
use ic_stable_structures::{storable::Bound, Storable};
use serde::{de::DeserializeOwned, Serialize};
use std::{borrow::Cow, io, ops::Deref};

const FORMAT_VERSION: u8 = 1;
const CBOR_MAP: u8 = 0b1010_0000;

pub(super) struct CompactCbor<T>(pub T);

impl<T> Deref for CompactCbor<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T: Serialize> CompactCbor<T> {
    pub(super) fn uncompressed_byte_len(&self) -> usize {
        // Step budgets intentionally continue counting the uncompressed CBOR size.
        let mut count = ByteCount(0);
        ciborium::into_writer(&self.0, &mut count).expect("Count uncompressed CBOR bytes");
        count.0
    }

    fn encode(&self) -> Vec<u8> {
        let mut value = Value::serialized(&self.0).expect("Serialize stable record");
        assert!(
            matches!(value, Value::Map(_)),
            "Stable record must be a CBOR map"
        );
        compact_fields(&mut value).expect("Compact stable record field names");

        let mut bytes = vec![FORMAT_VERSION];
        ciborium::into_writer(&value, &mut bytes).expect("Write compact stable record");
        bytes
    }
}

impl<T: Serialize + DeserializeOwned> Storable for CompactCbor<T> {
    const BOUND: Bound = Bound::Unbounded;

    fn to_bytes(&self) -> Cow<'_, [u8]> {
        Cow::Owned(self.encode())
    }

    fn into_bytes(self) -> Vec<u8> {
        self.encode()
    }

    fn from_bytes(bytes: Cow<'_, [u8]>) -> Self {
        Self(decode(&bytes).expect("Read stable record"))
    }
}

struct ByteCount(usize);

impl io::Write for ByteCount {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    match bytes.split_first() {
        Some((&FORMAT_VERSION, payload)) => {
            if !starts_with_map(payload) {
                return Err("Compact CBOR payload must be a map".into());
            }
            let mut value = read_exact_cbor(payload)?;
            restore_fields(&mut value)?;
            value.deserialized().map_err(|error| error.to_string())
        }
        Some(_) => Err("Unsupported stable record format".into()),
        None => Err("Empty stable record".into()),
    }
}

fn starts_with_map(bytes: &[u8]) -> bool {
    bytes
        .first()
        .is_some_and(|byte| byte & 0b1110_0000 == CBOR_MAP)
}

fn read_exact_cbor<T: DeserializeOwned>(mut bytes: &[u8]) -> Result<T, String> {
    let value = ciborium::from_reader(&mut bytes).map_err(|error| error.to_string())?;
    if !bytes.is_empty() {
        return Err("Trailing bytes in stable record".into());
    }
    Ok(value)
}

fn compact_fields(value: &mut Value) -> Result<(), &'static str> {
    match value {
        Value::Map(fields) => {
            for (key, value) in fields {
                let Value::Text(name) = key else {
                    return Err("Stable record map keys must be text");
                };
                if let Some(id) = field_id(name) {
                    *key = Value::from(id as u16);
                }
                compact_fields(value)?;
            }
        }
        Value::Array(values) => {
            for value in values {
                compact_fields(value)?;
            }
        }
        Value::Tag(_, value) => compact_fields(value)?,
        _ => (),
    }
    Ok(())
}

fn restore_fields(value: &mut Value) -> Result<(), &'static str> {
    match value {
        Value::Map(fields) => {
            // Known keys can occur as either their numeric alias or text.
            let mut seen_fields = [0u64; FIELD_NAMES.len().div_ceil(64)];
            for index in 0..fields.len() {
                let (previous, remaining) = fields.split_at_mut(index);
                let (key, value) = &mut remaining[0];
                let id = match key {
                    Value::Integer(id) => {
                        let id =
                            usize::try_from(*id).map_err(|_| "Invalid compact CBOR field ID")?;
                        let name = FIELD_NAMES.get(id).filter(|name| !name.is_empty()).ok_or("Unknown compact CBOR field ID")?;
                        *key = Value::Text((*name).to_owned());
                        Some(id)
                    }
                    Value::Text(name) => field_id(name),
                    _ => return Err("Compact CBOR map key must be text or a field ID"),
                };
                if let Some(id) = id {
                    let bit = 1 << (id % 64);
                    let seen = &mut seen_fields[id / 64];
                    if *seen & bit != 0 {
                        return Err("Duplicate logical field in compact CBOR");
                    }
                    *seen |= bit;
                } else if previous.iter().any(|(previous_key, _)| previous_key == key) {
                    return Err("Duplicate text field in compact CBOR");
                }
                restore_fields(value)?;
            }
        }
        Value::Array(values) => {
            for value in values {
                restore_fields(value)?;
            }
        }
        Value::Tag(_, value) => restore_fields(value)?,
        _ => (),
    }
    Ok(())
}

fn field_id(name: &str) -> Option<usize> {
    let position = FIELDS_BY_NAME
        .binary_search_by(|(field, _)| field.cmp(&name))
        .ok()?;
    Some(FIELDS_BY_NAME[position].1)
}

const FIELD_NAMES: [&str; 220] = {
    let mut names = [""; 220];
    let mut position = 0;
    while position < FIELDS_BY_NAME.len() {
        let (name, id) = FIELDS_BY_NAME[position];
        assert!(names[id].is_empty(), "Duplicate compact CBOR field ID");
        names[id] = name;
        position += 1;
    }
    names
};

// Existing field IDs are part of the stored format and must stay stable.
// Assign the next unused ID to each new field and keep entries sorted by name.
const FIELDS_BY_NAME: [(&str, usize); 217] = [
    ("action", 162),
    ("action_concurrency", 175),
    ("action_poll_max_bytes", 176),
    ("action_poll_max_records", 177),
    ("after", 134),
    ("after_neuron", 178),
    ("allowed_remaining", 70),
    ("applied", 63),
    ("attempt", 51),
    ("attempts", 135),
    ("balance", 213),
    ("ballot_conflict", 26),
    ("ballot_count", 45),
    ("ballot_source", 27),
    ("ballots", 136),
    ("before", 92),
    ("before_proposal", 98),
    ("canister_is_hotkey", 57),
    ("changed", 17),
    ("classified", 93),
    ("complete", 85),
    ("conflict_issue", 18),
    ("connect_event_id", 3),
    ("connected_ballots", 180),
    ("connected_count", 108),
    ("connected_full_neurons", 181),
    ("contract_version", 182),
    ("controller", 58),
    ("copy", 19),
    ("counts", 137),
    ("created_at", 118),
    ("cursor", 183),
    ("deadline_timestamp_seconds", 10),
    ("decided_at", 23),
    ("decision", 28),
    ("detection_changed", 71),
    ("discovery_source", 72),
    ("effect_unknown", 94),
    ("eligible_neurons", 138),
    ("entries", 44),
    ("entry_index", 1),
    ("error", 119),
    ("error_message_max_bytes", 184),
    ("event_id", 0),
    ("events", 120),
    ("exclude_topic", 112),
    ("failed", 139),
    ("fallback", 29),
    ("fallback_vote", 164),
    ("fallback_window_millis", 25),
    ("fetched_at", 14),
    ("final_check", 95),
    ("finish_sample", 214),
    ("finished", 185),
    ("finished_at", 90),
    ("first_connected_id", 186),
    ("first_seen_at", 73),
    ("first_source", 219),
    ("first_source_attempt", 74),
    ("found_in_ballot", 59),
    ("found_in_neuron_page", 60),
    ("full", 54),
    ("full_changed", 75),
    ("full_neurons", 140),
    ("governance_canister_id", 187),
    ("governance_decoding_quota", 188),
    ("governance_response_max_bytes", 189),
    ("governance_retry_delays_millis", 190),
    ("governance_skipping_quota", 191),
    ("governance_timeout_seconds", 192),
    ("has_conflict", 4),
    ("has_direct_authority", 61),
    ("heap_bytes", 215),
    ("id", 106),
    ("identity", 193),
    ("in_flight", 141),
    ("include_all_manage_neuron_proposals", 113),
    ("include_empty_neurons_readable_by_caller", 165),
    ("include_neurons_readable_by_caller", 166),
    ("include_public_neurons_in_full_neurons", 167),
    ("include_reward_status", 114),
    ("include_status", 115),
    ("incomplete_issue_event_id", 155),
    ("initial_cycles", 211),
    ("inserted", 16),
    ("invalid_full_neurons", 142),
    ("invalid_reward_status_issue", 46),
    ("issue_event_id", 6),
    ("issue_id", 168),
    ("issues", 143),
    ("kind", 96),
    ("known_vote", 30),
    ("known_weight", 31),
    ("last_applied_event_id", 86),
    ("last_attempt", 121),
    ("last_event_id", 102),
    ("last_issue", 122),
    ("last_observation_event_id", 87),
    ("last_step", 169),
    ("loaded", 55),
    ("method", 123),
    ("millis", 76),
    ("missing_deadline_issue", 47),
    ("mode", 101),
    ("neuron_detection_changed", 32),
    ("neuron_discovery_source", 77),
    ("neuron_id", 2),
    ("neuron_ids", 170),
    ("neuron_inserted", 33),
    ("neuron_page_ids", 194),
    ("neuron_source", 78),
    ("neuron_subaccounts", 171),
    ("neurons", 109),
    ("neurons_page_size", 195),
    ("next", 163),
    ("next_cursor", 156),
    ("next_run_time", 174),
    ("no_actions_required", 144),
    ("not_applicable", 145),
    ("not_required", 146),
    ("observed", 13),
    ("omit_large_fields", 116),
    ("origin", 104),
    ("outcome", 7),
    ("owner", 212),
    ("page", 124),
    ("page_number", 147),
    ("page_size", 56),
    ("parameters", 91),
    ("pending_attempts", 196),
    ("pending_uncertain", 148),
    ("permission_lost_issue", 79),
    ("position", 12),
    ("preparation_complete", 149),
    ("prepared_at", 97),
    ("previous", 20),
    ("previous_attempt_event_id", 125),
    ("previous_event_id", 105),
    ("processed", 99),
    ("processing_batch_max_bytes", 197),
    ("processing_batch_max_records", 198),
    ("processing_batch_metadata_max_bytes", 199),
    ("processing_health_delay_millis", 200),
    ("processing_step_delay_millis", 201),
    ("processor_issue", 202),
    ("progress", 103),
    ("proposal", 34),
    ("proposal_conflict", 35),
    ("proposal_conflict_issue_event_id", 36),
    ("proposal_id", 5),
    ("proposal_source", 37),
    ("proposals", 110),
    ("proposals_page_size", 203),
    ("read_preparation", 126),
    ("refresh", 158),
    ("refresh_decision", 80),
    ("refresh_window_permyriad", 65),
    ("refreshed_at_seconds", 81),
    ("request", 69),
    ("request_id", 52),
    ("request_origin", 68),
    ("request_outcome", 127),
    ("requests", 150),
    ("required", 151),
    ("resolution", 204),
    ("response_event_id", 64),
    ("retry", 128),
    ("return_self_describing_action", 117),
    ("revision", 50),
    ("reward_status", 11),
    ("rows", 159),
    ("rules_event_id", 67),
    ("run_finished_event_id", 216),
    ("run_id", 39),
    ("run_started_event_id", 172),
    ("scheduled_time", 160),
    ("seconds", 82),
    ("selected", 21),
    ("selected_full", 83),
    ("sent", 129),
    ("sent_at", 130),
    ("source_attempt", 15),
    ("stable_memory_bytes", 217),
    ("start", 111),
    ("start_reducing_after_seconds", 66),
    ("start_sample", 218),
    ("started_at", 207),
    ("started_event_id", 107),
    ("state", 131),
    ("status", 42),
    ("step", 49),
    ("succeeded", 100),
    ("successful_vote_request", 84),
    ("termination_reason", 173),
    ("time", 24),
    ("timestamp", 40),
    ("title", 43),
    ("title_omitted_for_size", 48),
    ("total", 152),
    ("total_observations", 88),
    ("total_pages_available", 157),
    ("total_rows", 89),
    ("unavailable", 153),
    ("uncertain_effect", 132),
    ("uncertain_effect_event_id", 133),
    ("unfinished_page", 208),
    ("unknown", 154),
    ("unknown_vote_issue", 38),
    ("usable", 22),
    ("value", 41),
    ("vote", 8),
    ("voting", 161),
    ("voting_power", 9),
    ("voting_power_refreshed_timestamp_seconds", 62),
    ("voting_power_rules", 209),
    ("wake_at", 53),
    ("work", 210),
];

#[cfg(test)]
mod tests {
    use super::*;
    use candid::Principal;
    use serde::Deserialize;

    #[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
    struct Record {
        event_id: u64,
        owner: Principal,
        vote: Vote,
        voting_power: u128,
        unassigned_field: Option<String>,
        #[serde(skip)]
        transient: u64,
    }

    #[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
    enum Vote {
        Submitted { entry_index: u64 },
        Pending,
    }

    fn record(id: u64) -> Record {
        Record {
            event_id: id,
            owner: Principal::from_slice(&[1, 2, 3]),
            vote: Vote::Submitted { entry_index: 0 },
            voting_power: u128::MAX,
            unassigned_field: Some("voting_power".into()),
            transient: 0,
        }
    }

    fn legacy_bytes(record: &Record) -> Vec<u8> {
        let mut bytes = Vec::new();
        ciborium::into_writer(record, &mut bytes).unwrap();
        bytes
    }

    fn compact_bytes(value: &Value) -> Vec<u8> {
        let mut bytes = vec![FORMAT_VERSION];
        ciborium::into_writer(value, &mut bytes).unwrap();
        bytes
    }

    #[test]
    fn frozen_ids_and_alias_lookup() {
        assert_eq!(FIELD_NAMES.len(), 220);
        assert_eq!(field_id("event_id"), Some(0));
        assert_eq!(field_id("entry_index"), Some(1));
        assert_eq!(field_id("voting_power"), Some(9));
        assert_eq!(field_id("first_source"), Some(219));
        assert_eq!(FIELD_NAMES[1], "entry_index");
        assert!(FIELDS_BY_NAME.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for (id, name) in FIELD_NAMES.iter().enumerate() {
            if !name.is_empty() {
                assert_eq!(field_id(name), Some(id));
            }
        }
    }

    #[test]
    fn compact_format_preserves_values_and_uncompressed_size() {
        let mut original = record(0);
        original.transient = 42;
        let stored = CompactCbor(original);
        let legacy = legacy_bytes(&stored);
        let compact = stored.to_bytes();
        assert_eq!(compact[0], FORMAT_VERSION);
        assert!(compact.len() < legacy.len());
        assert_eq!(stored.uncompressed_byte_len(), legacy.len());

        let payload: Value = read_exact_cbor(&compact[1..]).unwrap();
        let fields = payload.as_map().unwrap();
        assert!(fields
            .iter()
            .any(|(key, value)| { *key == Value::from(0u8) && *value == Value::from(0u8) }));
        assert!(fields.iter().any(|(key, value)| {
            key.as_text() == Some("unassigned_field") && value.as_text() == Some("voting_power")
        }));
        assert!(fields.iter().any(|(key, value)| {
            *key == Value::from(field_id("vote").unwrap() as u16)
                && value.as_map().unwrap()[0].0.as_text() == Some("Submitted")
        }));
        assert!(decode::<Record>(&legacy).is_err());
        assert_eq!(decode::<Record>(&compact).unwrap(), record(0));
        assert_eq!(legacy_bytes(&decode::<Record>(&compact).unwrap()), legacy);
    }

    #[test]
    fn rejects_bad_formats_and_ambiguous_compact_fields() {
        let stored = CompactCbor(record(0));
        let mut compact = stored.encode();
        compact.push(0);
        assert!(decode::<Record>(&compact).is_err());
        let mut legacy = legacy_bytes(&stored);
        legacy.push(0);
        assert!(decode::<Record>(&legacy).is_err());
        for input in [&[][..], &[2, 0xa0], &[1, 0xa1], &[1, 0x82, 0, 0]] {
            assert!(decode::<Record>(input).is_err());
        }

        let id_zero = Value::from(0u8);
        let field = Value::from("event_id");
        let unknown = Value::from("unassigned_field");
        for keys in [
            vec![Value::from(FIELD_NAMES.len() as u16)],
            vec![Value::from(-1i8)],
            vec![Value::Bool(false)],
            vec![id_zero.clone(), id_zero.clone()],
            vec![id_zero.clone(), field.clone()],
            vec![field, id_zero],
            vec![unknown.clone(), unknown],
        ] {
            let payload = Value::Map(keys.into_iter().map(|key| (key, Value::Null)).collect());
            assert!(decode::<Value>(&compact_bytes(&payload)).is_err());
        }
    }
}
