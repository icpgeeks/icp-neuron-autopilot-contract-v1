use std::ops::Bound::Included;

use contract_canister_api::{
    get_run_history::{GetRunHistoryResult, RunHistoryFilter},
    types::{report::*, storage::RunStatistics},
};

use super::RunsStorage;
use crate::{components::factory::RUN_HISTORY_RETENTION_LIMIT, model::run_data::NeuronRecord};

impl RunsStorage {
    pub fn run_statistics(&self) -> RunStatistics {
        RunStatistics {
            completed: self.history_bounds(RunHistoryFilter::Completed).next,
            partial: self.history_bounds(RunHistoryFilter::Partial).next,
            failed: self.history_bounds(RunHistoryFilter::Failed).next,
        }
    }

    pub fn report_history(
        &self,
        filter: RunHistoryFilter,
        start: u64,
        count: u64,
    ) -> GetRunHistoryResult {
        let bounds = self.history_bounds(filter);
        let total_count = bounds.len();
        let end = bounds.next.saturating_sub(start).max(bounds.first);
        let first = end.saturating_sub(count).max(bounds.first);
        let runs = self
            .history_index(filter)
            .range(first..end)
            .rev()
            .map(|entry| {
                let card = self.get(entry.value()).expect("Missing history card");
                self.report_summary(&card)
                    .expect("History contains an unfinished run")
            })
            .collect();
        GetRunHistoryResult {
            total_count,
            runs,
            retention_limit: RUN_HISTORY_RETENTION_LIMIT,
        }
    }

    pub fn report_record(
        &self,
        run_id: u64,
        key: ReportRecordKey,
    ) -> Result<RunReportRecord, ReportReadError> {
        let record = match key {
            ReportRecordKey::Neuron { neuron_id } => self
                .records
                .neurons
                .get(&(run_id, neuron_id))
                .map(|row| row.0)
                .or_else(|| {
                    self.was_connected(run_id, neuron_id)
                        .then(NeuronRecord::default)
                })
                .map(|row| RunReportRecord::Neuron(row.report(neuron_id))),
            ReportRecordKey::Proposal { proposal_id } => self
                .records
                .proposals
                .get(&(run_id, proposal_id))
                .map(|row| RunReportRecord::Proposal(row.0.report(proposal_id))),
            ReportRecordKey::Ballot {
                proposal_id,
                neuron_id,
            } => self
                .records
                .ballots
                .get(&(run_id, (proposal_id, neuron_id)))
                .map(|row| RunReportRecord::Ballot(row.0.value.report(proposal_id, neuron_id))),
            ReportRecordKey::Request { request_id } => self
                .get_request(run_id, request_id)
                .map(|row| RunReportRecord::Request(row.report(request_id))),
            ReportRecordKey::Attempt {
                request_id,
                attempt,
            } => {
                let request = self
                    .get_request(run_id, request_id)
                    .ok_or(ReportReadError::RecordNotFound)?;
                self.records
                    .attempts
                    .get(&(run_id, (request_id, attempt)))
                    .map(|row| {
                        RunReportRecord::Attempt(row.0.report(
                            request_id,
                            attempt,
                            request.kind.action().is_some(),
                        ))
                    })
            }
            ReportRecordKey::Issue { issue_id } => self
                .get_issue(run_id, issue_id)
                .map(|row| RunReportRecord::Issue(row.report(issue_id))),
        };
        record
            .map(|record| self.with_action_result(run_id, record))
            .ok_or(ReportReadError::RecordNotFound)
    }

    fn with_action_result(&self, run_id: u64, mut record: RunReportRecord) -> RunReportRecord {
        let request_id = match &record {
            RunReportRecord::Neuron(row) => match &row.refresh_decision {
                ReportDecision::Required { request_id, .. } => Some(*request_id),
                _ => None,
            },
            RunReportRecord::Ballot(row) => match &row.decision {
                ReportDecision::Required { request_id, .. } => Some(*request_id),
                _ => None,
            },
            _ => None,
        };
        let result = request_id.and_then(|id| {
            self.get_request(run_id, id)
                .map(|request| ReportActionResult {
                    request_id: id,
                    outcome: request.report(id).outcome,
                })
        });
        match &mut record {
            RunReportRecord::Neuron(row) => row.action_result = result,
            RunReportRecord::Ballot(row) => row.action_result = result,
            _ => {}
        }
        record
    }

    fn visible_ballot_keys(
        &self,
        run_id: u64,
        proposal_id: u64,
    ) -> impl Iterator<Item = ReportRecordKey> + '_ {
        let bounds = (
            Included((run_id, (proposal_id, 0))),
            Included((run_id, (proposal_id, u64::MAX))),
        );
        self.records.ballots.range(bounds).filter_map(move |entry| {
            let ballot = entry.value().0.value;
            (ballot.connect_event_id.is_some() && !ballot.is_known_zero()).then(|| {
                ReportRecordKey::Ballot {
                    proposal_id,
                    neuron_id: entry.key().1 .1,
                }
            })
        })
    }

    pub fn report_page(
        &self,
        run_id: u64,
        collection: ReportCollection,
        start: u64,
        count: u64,
    ) -> Result<ReportPage, ReportReadError> {
        let card = self.get(run_id).ok_or(ReportReadError::RunNotFound)?;
        let counts = card.counts;
        let bounds = (Included((run_id, 0)), Included((run_id, u64::MAX)));
        let direct_bounds = (Included((run_id, start)), Included((run_id, u64::MAX)));
        let (total_count, mut skip, keys): (
            u64,
            u64,
            Box<dyn Iterator<Item = ReportRecordKey> + '_>,
        ) = match collection {
            ReportCollection::Neurons => (
                counts.neurons,
                start,
                Box::new(
                    self.records
                        .neurons
                        .keys_range(bounds)
                        .map(|(_, neuron_id)| ReportRecordKey::Neuron { neuron_id }),
                ),
            ),
            ReportCollection::Following => (
                counts.connected_count,
                start,
                Box::new(
                    self.following_ids(run_id, card.first_connected_id)
                        .map(|neuron_id| ReportRecordKey::Neuron { neuron_id }),
                ),
            ),
            ReportCollection::Proposals => (
                counts.proposals,
                start,
                Box::new(
                    self.records
                        .proposals
                        .keys_range(bounds)
                        .map(|(_, proposal_id)| ReportRecordKey::Proposal { proposal_id }),
                ),
            ),
            // These IDs are dense and zero-based within a run.
            ReportCollection::Requests => (
                counts.requests,
                0,
                Box::new(
                    self.records
                        .requests
                        .keys_range(direct_bounds)
                        .map(|(_, request_id)| ReportRecordKey::Request { request_id }),
                ),
            ),
            ReportCollection::Issues => (
                counts.issues,
                0,
                Box::new(
                    self.records
                        .issues
                        .keys_range(direct_bounds)
                        .map(|(_, issue_id)| ReportRecordKey::Issue { issue_id }),
                ),
            ),
            ReportCollection::Ballots { proposal_id } => {
                if !self.records.proposals.contains_key(&(run_id, proposal_id)) {
                    return Err(ReportReadError::RecordNotFound);
                }
                // Count and page the same visible keys; raw records remain available by direct key.
                let total = self
                    .visible_ballot_keys(run_id, proposal_id)
                    .fold(0u64, |total, _| total + 1);
                (
                    total,
                    start,
                    Box::new(self.visible_ballot_keys(run_id, proposal_id)),
                )
            }
            ReportCollection::Attempts { request_id } => {
                if !self.records.requests.contains_key(&(run_id, request_id)) {
                    return Err(ReportReadError::RecordNotFound);
                }
                let bounds = (
                    Included((run_id, (request_id, 0))),
                    Included((run_id, (request_id, u64::MAX))),
                );
                let total = self
                    .records
                    .attempts
                    .keys_range(bounds)
                    .fold(0u64, |total, _| total + 1);
                (
                    total,
                    start,
                    Box::new(self.records.attempts.keys_range(bounds).map(
                        move |(_, (_, attempt))| ReportRecordKey::Attempt {
                            request_id,
                            attempt,
                        },
                    )),
                )
            }
        };
        let mut page = ReportPage {
            records: Vec::new(),
            total_count,
        };
        if start >= total_count {
            return Ok(page);
        }
        // Linked actions are read only for the returned slice.
        let keys = keys.skip_while(move |_| {
            if skip == 0 {
                false
            } else {
                skip -= 1;
                true
            }
        });
        for key in keys.take(count as usize) {
            page.records.push(self.report_record(run_id, key)?);
        }
        Ok(page)
    }
}
