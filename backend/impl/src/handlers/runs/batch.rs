use crate::components::Settings;

pub struct BatchBudget {
    records: usize,
    bytes: usize,
    max_records: usize,
    max_bytes: usize,
}

impl BatchBudget {
    pub const PROPOSAL_APPLY_MAX_RECORDS: usize = 1_050;
    pub const PROPOSAL_APPLY_MAX_BYTES: usize = 512 * 1024;
    const PROPOSAL_OBSERVE_MAX_RECORDS: usize = 500;
    const PROPOSAL_OBSERVE_MAX_BYTES: usize = 256 * 1024;
    const ACTION_POLL_MAX_RECORDS_PER_STEP: usize = 2_000;
    const ACTION_POLL_MAX_BYTES_PER_STEP: usize = 1024 * 1024;

    pub fn new(settings: &Settings) -> Self {
        Self {
            records: 0,
            bytes: settings.processing_batch_metadata_max_bytes,
            max_records: settings.processing_batch_max_records,
            max_bytes: settings.processing_batch_max_bytes,
        }
    }

    pub fn proposal_apply(settings: &Settings) -> Self {
        Self {
            max_records: Self::PROPOSAL_APPLY_MAX_RECORDS,
            max_bytes: Self::PROPOSAL_APPLY_MAX_BYTES,
            ..Self::new(settings)
        }
    }

    pub fn proposal_observe(settings: &Settings) -> Self {
        Self {
            max_records: Self::PROPOSAL_OBSERVE_MAX_RECORDS,
            max_bytes: Self::PROPOSAL_OBSERVE_MAX_BYTES,
            ..Self::new(settings)
        }
    }

    pub fn action_poll(settings: &Settings) -> Self {
        Self {
            max_records: Self::ACTION_POLL_MAX_RECORDS_PER_STEP,
            max_bytes: Self::ACTION_POLL_MAX_BYTES_PER_STEP,
            ..Self::new(settings)
        }
    }

    pub fn take(&mut self, records: usize, bytes: usize) -> bool {
        if records > self.max_records.saturating_sub(self.records)
            || bytes > self.max_bytes.saturating_sub(self.bytes)
        {
            return false;
        }
        self.records += records;
        self.bytes += bytes;
        true
    }

    pub fn is_empty(&self) -> bool {
        self.records == 0
    }
}
