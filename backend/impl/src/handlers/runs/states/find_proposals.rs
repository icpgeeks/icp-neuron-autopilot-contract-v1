use std::{
    collections::{btree_map::Entry, BTreeMap, BTreeSet},
    rc::Rc,
};

use common_canister_impl::stable_structures::CBor;
use contract_canister_api::types::{
    events::{
        EventEntryRef, InputCursor, PageRowEffect, ProposalObservation, ProposalObservationParent,
        ProposalPageObservation, ReadRequestParameters,
    },
    storage::{ProcessingError, RunStep},
};
use ic_stable_structures::Storable;

use crate::{
    components::{governance::proposals as wire, Environment, Settings},
    handlers::runs::{
        batch::BatchBudget,
        processor::ProcessingResult,
        requests::{execute_read, model_error, ReadOutcome},
    },
    model::{run_data::*, runs::RunUpdate},
    mutate_state, read_state,
};

// Reserve the effect, source sidecar, row keys and the encoded Connect event reference.
const MAX_EFFECT_BYTES: usize = 288;
const APPLY_PAGE_MAX_ROWS: usize = 500;
const APPLY_PAGE_EFFECTS_MAX_BYTES: usize = APPLY_PAGE_MAX_ROWS * MAX_EFFECT_BYTES;

pub async fn process(
    env: &Environment,
    checkpoint: RunCheckpoint,
) -> Result<ProcessingResult, ProcessingError> {
    let work = read_state(|state| state.get_model().get_active_run()).and_then(|card| {
        if card.checkpoint() != Some(checkpoint) {
            return None;
        }
        match card.work?.position {
            RunPosition::FindProposals(work) => Some(work),
            _ => None,
        }
    });
    let Some(mut work) = work else {
        return Ok(ProcessingResult::Stale);
    };
    if work.final_check.is_some() {
        return check_final_data(env, checkpoint, work);
    }
    if work.buffered {
        let buffer = read_state(|state| state.get_model().get_proposal_page_buffer())
            .filter(|buffer| {
                buffer.run_id == checkpoint.run_id
                    && work.request.is_some_and(|request| {
                        request.request_id == buffer.request.request_id
                            && request.attempt == buffer.request.attempt
                    })
            })
            .ok_or_else(|| model_error(env, "Buffered proposal response is unavailable"))?;
        if buffer.observations.references.borrow().len() < buffer.observations.entries.len() {
            return observe_page(env, checkpoint, &buffer);
        }
        return if buffer.classified {
            apply_page(env, checkpoint, work)
        } else {
            classify_page(env, checkpoint, work)
        };
    }
    let now = env.time.get_current_unix_epoch_time_millis();
    let Some(request) = work.request else {
        mutate_state(|state| {
            state.get_model_mut().update_run(now, checkpoint, |update| {
                work.request = Some(update.prepare_read(
                    now,
                    ReadRequestParameters::ProposalPage(wire::request_parameters(
                        work.before_proposal,
                        work.page_size,
                    )),
                ));
                update.set_proposal_load(LoadResult::Loading);
                update.save_input_position(RunPosition::FindProposals(work));
            })
        })
        .map_err(|error| model_error(env, error))?;
        return Ok(ProcessingResult::Continue);
    };
    match execute_read::<wire::ListProposalInfoResponse>(env, checkpoint, request).await? {
        ReadOutcome::Stale => Ok(ProcessingResult::Stale),
        ReadOutcome::Retry {
            checkpoint,
            request,
            retry_at,
        } => {
            let now = env.time.get_current_unix_epoch_time_millis();
            work.request = Some(request);
            mutate_state(|state| {
                state.get_model_mut().update_run(now, checkpoint, |update| {
                    update.save_input_position(RunPosition::FindProposals(work));
                })
            })
            .map_err(|error| model_error(env, error))?;
            Ok(ProcessingResult::Schedule {
                scheduled_time: retry_at,
            })
        }
        ReadOutcome::Succeeded { checkpoint, value } => {
            let fetched_at = env.time.get_current_unix_epoch_time_millis();
            let buffer = normalize_page(
                &env.settings,
                checkpoint.run_id,
                request,
                work.before_proposal,
                value,
                fetched_at,
            );
            work.buffered = true;
            work.offset = 0;
            work.classification_offset = 0;
            work.page_issue_start = None;
            mutate_state(|state| {
                state
                    .get_model_mut()
                    .update_run(fetched_at, checkpoint, |update| {
                        update.receive_input_page(
                            request,
                            buffer.observations.entries.len(),
                            buffer.rows.len(),
                            None,
                        );
                        update.set_input_position(RunPosition::FindProposals(work));
                    })?;
                state.get_model_mut().set_proposal_page_buffer(Some(buffer));
                Ok::<_, crate::model::runs::RunUpdateError>(())
            })
            .map_err(|error| model_error(env, error))?;
            Ok(ProcessingResult::Continue)
        }
        ReadOutcome::Failed {
            checkpoint,
            issue_id,
            failure,
        } => {
            let now = env.time.get_current_unix_epoch_time_millis();
            work.request = None;
            mutate_state(|state| {
                state.get_model_mut().update_run(now, checkpoint, |update| {
                    if wire::can_reduce_page(failure.kind) && work.page_size > 1 {
                        // The last applied exclusive cursor stays unchanged when the page shrinks.
                        work.page_size = (work.page_size / 2).max(1);
                        update.save_input_position(RunPosition::FindProposals(work));
                    } else {
                        work.incomplete_issue.get_or_insert(issue_id);
                        finish_loading(update, &work);
                    }
                })
            })
            .map_err(|error| model_error(env, error))?;
            Ok(ProcessingResult::Continue)
        }
    }
}

fn normalize_page(
    settings: &Settings,
    run_id: u64,
    request: RequestAttempt,
    before: Option<u64>,
    response: wire::ListProposalInfoResponse,
    fetched_at: u64,
) -> BufferedProposalPage {
    let empty = response.proposal_info.is_empty();
    let mut cursor_valid = true;
    let mut proposals: BTreeMap<u64, (usize, ProposalRecord)> = BTreeMap::new();
    let mut ballots: BTreeMap<(u64, u64), (usize, BallotRecord)> = BTreeMap::new();
    let mut sources = ProposalPageSources::default();
    let mut issue_sources = Vec::new();
    let mut traversal_sources = Vec::new();
    let mut issues = vec![];
    let mut traversal_issues = vec![];
    let mut source_proposal_ids = vec![];
    let source_attempt = (request.request_id, request.attempt);
    let request_scope = || IssueScope::Request {
        request_id: request.request_id,
        attempt: Some(request.attempt),
    };
    for (position, proposal) in response.proposal_info.into_iter().enumerate() {
        let id = proposal.id.as_ref().map(|id| id.id);
        source_proposal_ids.push(id);
        let parent = sources.entries.len();
        sources.proposal_entries.push(parent);
        let title = proposal.proposal.and_then(
            |wire::Proposal {
                 title,
                 summary: _summary,
             }| title,
        );
        let mut observation = ProposalObservation {
            ballot_count: proposal.ballots.len() as u64,
            position: position as u64,
            proposal_id: id,
            title: title.clone(),
            title_omitted_for_size: false,
            deadline_timestamp_seconds: proposal.deadline_timestamp_seconds,
            reward_status: proposal.reward_status,
            status: proposal.status,
        };
        if !BatchBudget::new(settings).take(
            1,
            CBor(ProposalPageObservation::Proposal(observation.clone()))
                .to_bytes()
                .len(),
        ) {
            observation.title = None;
            observation.title_omitted_for_size = true;
        }
        sources
            .entries
            .push(PendingProposalObservation::Proposal(observation));
        let Some(proposal_id) = id else {
            cursor_valid = false;
            traversal_issues.push(page_issue(
                settings,
                fetched_at,
                request,
                request_scope(),
                "Proposal has no ID".into(),
            ));
            traversal_sources.push(vec![parent]);
            for (position, (neuron_id, ballot)) in proposal.ballots.into_iter().enumerate() {
                let source = sources.entries.len();
                sources.entries.push(PendingProposalObservation::Ballot {
                    parent,
                    position: position as u64,
                    neuron_id,
                    vote: ballot.vote,
                    voting_power: ballot.voting_power,
                });
                sources
                    .unassociated_neurons
                    .entry(neuron_id)
                    .or_insert(source);
            }
            continue;
        };
        let usable = proposal.deadline_timestamp_seconds.is_some()
            && proposal.reward_status == wire::ACCEPT_VOTES;
        let missing_deadline_issue = if proposal.deadline_timestamp_seconds.is_none() {
            let index = issues.len();
            issues.push(page_issue(
                settings,
                fetched_at,
                request,
                IssueScope::Proposal { proposal_id },
                "Governance did not return deadline_timestamp_seconds".into(),
            ));
            issue_sources.push(vec![parent]);
            Some(index)
        } else {
            None
        };
        let invalid_reward_status_issue = if proposal.reward_status != wire::ACCEPT_VOTES {
            let index = issues.len();
            issues.push(page_issue(
                settings,
                fetched_at,
                request,
                IssueScope::Proposal { proposal_id },
                format!(
                    "Proposal does not have the requested AcceptVotes status: {}",
                    proposal.reward_status
                ),
            ));
            issue_sources.push(vec![parent]);
            Some(index)
        } else {
            None
        };
        let record = ProposalRecord {
            fetched_at,
            source_attempt,
            usable,
            title,
            deadline_timestamp_seconds: proposal.deadline_timestamp_seconds,
            reward_status: proposal.reward_status,
            status: proposal.status,
            has_conflict: false,
            missing_deadline_issue: None,
            invalid_reward_status_issue: None,
            conflict_issue: None,
            pending_missing_deadline_issue: missing_deadline_issue,
            pending_invalid_reward_status_issue: invalid_reward_status_issue,
            pending_conflict_issue: None,
        };
        match proposals.entry(proposal_id) {
            Entry::Vacant(entry) => {
                entry.insert((parent, record));
            }
            Entry::Occupied(mut entry) => {
                let (previous_source, previous) = entry.get();
                let previous_source = *previous_source;
                let issue = proposal_copy_issue(proposal_id, previous, &record);
                let (mut merged, _, incoming_selected) =
                    previous.clone().merge_with_selection(record);
                if let Some(mut issue) = issue {
                    let index = issues.len();
                    issue.limit_message(settings.error_message_max_bytes);
                    issues.push(issue);
                    issue_sources.push(vec![previous_source, parent]);
                    if merged.has_conflict {
                        merged.pending_conflict_issue.get_or_insert(index);
                    }
                }
                entry.insert((
                    if incoming_selected {
                        parent
                    } else {
                        previous_source
                    },
                    merged,
                ));
            }
        }
        for (position, (neuron_id, ballot)) in proposal.ballots.into_iter().enumerate() {
            let source = sources.entries.len();
            sources.entries.push(PendingProposalObservation::Ballot {
                parent,
                position: position as u64,
                neuron_id,
                vote: ballot.vote,
                voting_power: ballot.voting_power,
            });
            let usable = matches!(
                ballot.vote,
                wire::VOTE_UNSPECIFIED | wire::VOTE_YES | wire::VOTE_NO
            );
            let unknown_vote_issue = if !usable {
                let index = issues.len();
                issues.push(page_issue(
                    settings,
                    fetched_at,
                    request,
                    IssueScope::Ballot {
                        proposal_id,
                        neuron_id,
                    },
                    format!("Unknown ballot vote: {}", ballot.vote),
                ));
                issue_sources.push(vec![source]);
                Some(index)
            } else {
                None
            };
            let record = BallotRecord {
                connect_event_id: None,
                fetched_at,
                source_attempt,
                vote: ballot.vote,
                voting_power: ballot.voting_power,
                usable,
                has_conflict: false,
                unknown_vote_issue: None,
                conflict_issue: None,
                pending_unknown_vote_issue: unknown_vote_issue,
                pending_conflict_issue: None,
                decision: None,
            };
            match ballots.entry((proposal_id, neuron_id)) {
                Entry::Vacant(entry) => {
                    entry.insert((source, record));
                }
                Entry::Occupied(mut entry) => {
                    let (previous_source, previous) = entry.get();
                    let previous_source = *previous_source;
                    let issue = ballot_copy_issue(proposal_id, neuron_id, previous, &record);
                    let (mut merged, _) = previous.clone().merge(record);
                    if let Some(mut issue) = issue {
                        let index = issues.len();
                        issue.limit_message(settings.error_message_max_bytes);
                        issues.push(issue);
                        issue_sources.push(vec![previous_source, source]);
                        merged.pending_conflict_issue.get_or_insert(index);
                    }
                    entry.insert((previous_source, merged));
                }
            }
        }
    }
    let mut rows = vec![];
    for (proposal_id, (source, record)) in proposals {
        let mut sized_record = record.clone();
        if record.pending_missing_deadline_issue.is_some() {
            sized_record.missing_deadline_issue = Some(u64::MAX);
        }
        if record.pending_invalid_reward_status_issue.is_some() {
            sized_record.invalid_reward_status_issue = Some(u64::MAX);
        }
        if record.pending_conflict_issue.is_some() {
            sized_record.conflict_issue = Some(u64::MAX);
        }
        let size = CBor(sized_record).to_bytes().len() + std::mem::size_of::<(u64, u64)>();
        if !BatchBudget::new(settings).take(1, size) {
            cursor_valid = false;
            traversal_issues.push(page_issue(
                settings,
                fetched_at,
                request,
                IssueScope::Proposal { proposal_id },
                "Proposal metadata exceeds the local record byte limit".into(),
            ));
            traversal_sources.push(vec![source]);
        } else {
            sources.proposals.insert(proposal_id, source);
            rows.push(ProposalPageRow::Proposal {
                proposal_id,
                record,
            });
        }
    }
    rows.extend(
        ballots
            .into_iter()
            .map(|(key @ (proposal_id, neuron_id), (source, record))| {
                sources.ballots.insert(key, source);
                ProposalPageRow::Ballot {
                    proposal_id,
                    neuron_id,
                    record,
                }
            }),
    );
    rows.extend(
        sources
            .unassociated_neurons
            .keys()
            .map(|&neuron_id| ProposalPageRow::Neuron { neuron_id }),
    );
    sources.issues = issue_sources;
    sources.issues.extend(traversal_sources);
    // Persist diagnostics before their data, so an interrupted page can still explain saved records.
    let rows = issues
        .into_iter()
        .map(ProposalPageRow::Issue)
        .chain(
            traversal_issues
                .into_iter()
                .map(ProposalPageRow::TraversalIssue),
        )
        .chain(rows)
        .collect();
    BufferedProposalPage {
        run_id,
        request,
        fetched_at,
        before,
        rows,
        source_proposal_ids,
        observations: Rc::new(sources),
        classification_issue_sources: Vec::new(),
        source_is_new: Vec::new(),
        classified: false,
        next_before: None,
        empty,
        cursor_valid,
    }
}

fn page_issue(
    settings: &Settings,
    time: u64,
    request: RequestAttempt,
    scope: IssueScope,
    message: String,
) -> RunIssue {
    let mut issue = RunIssue {
        time,
        scope,
        source_attempt: Some((request.request_id, request.attempt)),
        reject_code: None,
        governance_error_type: None,
        message,
        truncated: false,
    };
    issue.limit_message(settings.error_message_max_bytes);
    issue
}

fn ballot_neuron(
    time: u64,
    request: RequestAttempt,
    connect_event_id: Option<u64>,
) -> NeuronRecord {
    NeuronRecord {
        connect_event_id,
        found_in_neuron_page: false,
        found_in_ballot: true,
        first_seen_at: Some(time),
        first_source_attempt: Some((request.request_id, request.attempt)),
        discovery_source: None,
        full: None,
        successful_vote_request: None,
        permission_lost_issue: None,
        refresh_decision: None,
    }
}

fn observe_page(
    env: &Environment,
    checkpoint: RunCheckpoint,
    buffer: &BufferedProposalPage,
) -> Result<ProcessingResult, ProcessingError> {
    let references = buffer.observations.references.borrow();
    let start = references.len();
    let mut budget = BatchBudget::proposal_observe(&env.settings);
    let mut entries = Vec::new();
    for (index, entry) in buffer.observations.entries[start..].iter().enumerate() {
        let observed = match entry {
            PendingProposalObservation::Proposal(proposal) => {
                ProposalPageObservation::Proposal(proposal.clone())
            }
            PendingProposalObservation::Ballot {
                parent,
                position,
                neuron_id,
                vote,
                voting_power,
            } => {
                let proposal = if *parent < start {
                    ProposalObservationParent::EarlierEvent(references[*parent])
                } else {
                    assert!(
                        *parent - start < index,
                        "Ballot observation must follow its proposal"
                    );
                    ProposalObservationParent::EarlierEntry((*parent - start) as u64)
                };
                ProposalPageObservation::Ballot {
                    proposal,
                    position: *position,
                    neuron_id: *neuron_id,
                    vote: *vote,
                    voting_power: *voting_power,
                }
            }
        };
        if !budget.take(1, CBor(observed.clone()).to_bytes().len()) {
            break;
        }
        entries.push(observed);
    }
    drop(references);
    if entries.is_empty() {
        return Err(model_error(
            env,
            "A proposal observation exceeds the local batch limit",
        ));
    }
    let count = entries.len();
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        state.get_model_mut().update_run(now, checkpoint, |update| {
            let event_id =
                update.observe_proposals(buffer.request, buffer.fetched_at, start, entries);
            buffer
                .observations
                .references
                .borrow_mut()
                .extend((0..count).map(|entry_index| EventEntryRef {
                    event_id,
                    entry_index: entry_index as u64,
                }));
        })
    })
    .map_err(|error| model_error(env, error))?;
    Ok(ProcessingResult::Continue)
}

fn classify_page(
    env: &Environment,
    checkpoint: RunCheckpoint,
    mut work: ProposalLoadWork,
) -> Result<ProcessingResult, ProcessingError> {
    let saved = read_state(|state| state.get_model().get_proposal_page_buffer())
        .filter(|buffer| {
            buffer.run_id == checkpoint.run_id
                && work.request.is_some_and(|request| {
                    request.request_id == buffer.request.request_id
                        && request.attempt == buffer.request.attempt
                })
        })
        .ok_or_else(|| model_error(env, "Buffered proposal response is unavailable"))?;
    let mut buffer = (*saved).clone();
    if work.classification_offset != buffer.source_is_new.len() {
        return Err(model_error(
            env,
            "Proposal page classification position is inconsistent",
        ));
    }
    let mut seen_in_page: BTreeSet<u64> = buffer
        .source_proposal_ids
        .iter()
        .zip(&buffer.source_is_new)
        .filter_map(|(id, is_new)| if *is_new { *id } else { None })
        .collect();
    let mut next_index = work.classification_offset;
    let mut budget = BatchBudget::new(&env.settings);
    let mut traversal_issues = Vec::new();
    while let Some(proposal_id) = buffer.source_proposal_ids.get(next_index).copied() {
        let previous = proposal_id.and_then(|id| {
            read_state(|state| state.get_model().get_run_proposal(checkpoint.run_id, id))
        });
        let size = previous
            .as_ref()
            .map(|record| CBor(record.clone()).to_bytes().len() + std::mem::size_of::<(u64, u64)>())
            .unwrap_or(0);
        if !budget.take(1, size) {
            break;
        }
        let is_new = proposal_id.is_some_and(|id| previous.is_none() && seen_in_page.insert(id));
        buffer.source_is_new.push(is_new);
        if is_new {
            let id = proposal_id.expect("New proposal has an ID");
            let previous_new = buffer.next_before;
            if buffer.before.is_some_and(|before| id >= before)
                || previous_new.is_some_and(|previous| id >= previous)
            {
                buffer.cursor_valid = false;
                traversal_issues.push(page_issue(&env.settings, buffer.fetched_at, buffer.request,
                    IssueScope::Proposal { proposal_id: id },
                    format!("New proposal ID does not advance the cursor: previous {previous_new:?}, before {:?}, received {id}", buffer.before)));
                buffer
                    .classification_issue_sources
                    .push(vec![buffer.observations.proposal_entries[next_index]]);
            }
            buffer.next_before = Some(id);
        }
        next_index += 1;
    }
    if budget.is_empty() && next_index < buffer.source_proposal_ids.len() {
        return Err(model_error(
            env,
            "A proposal ID check exceeds the local batch limit",
        ));
    }
    work.classification_offset = next_index;
    if next_index == buffer.source_proposal_ids.len() {
        buffer.classified = true;
        if !buffer.empty && buffer.next_before.is_none() {
            buffer.cursor_valid = false;
            traversal_issues.push(page_issue(
                &env.settings,
                buffer.fetched_at,
                buffer.request,
                IssueScope::Request {
                    request_id: buffer.request.request_id,
                    attempt: Some(buffer.request.attempt),
                },
                "Proposal page has no new IDs".into(),
            ));
            buffer.classification_issue_sources.push(vec![]);
        }
    }
    let added = traversal_issues.len();
    let insert_at = buffer
        .rows
        .iter()
        .position(|row| {
            matches!(
                row,
                ProposalPageRow::Proposal { .. }
                    | ProposalPageRow::Ballot { .. }
                    | ProposalPageRow::Neuron { .. }
            )
        })
        .unwrap_or(buffer.rows.len());
    buffer.rows.splice(
        insert_at..insert_at,
        traversal_issues
            .into_iter()
            .map(ProposalPageRow::TraversalIssue),
    );
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        state
            .get_model_mut()
            .update_run(now, checkpoint, |update| {
                if added != 0 {
                    update.add_input_rows(buffer.request, added);
                }
                update.save_input_position(RunPosition::FindProposals(work));
                assert!(
                    update.metadata_size() <= env.settings.processing_batch_metadata_max_bytes / 2,
                    "Run metadata exceeds its reserved batch budget"
                );
            })?;
        state.get_model_mut().set_proposal_page_buffer(Some(buffer));
        Ok::<_, crate::model::runs::RunUpdateError>(())
    })
    .map_err(|error| model_error(env, error))?;
    Ok(ProcessingResult::Continue)
}

fn apply_page(
    env: &Environment,
    checkpoint: RunCheckpoint,
    mut work: ProposalLoadWork,
) -> Result<ProcessingResult, ProcessingError> {
    let buffer = read_state(|state| state.get_model().get_proposal_page_buffer())
        .filter(|buffer| {
            buffer.run_id == checkpoint.run_id
                && work.request.is_some_and(|request| {
                    request.request_id == buffer.request.request_id
                        && request.attempt == buffer.request.attempt
                })
        })
        .ok_or_else(|| model_error(env, "Buffered proposal response is unavailable"))?;
    let mut budget = BatchBudget::proposal_apply(&env.settings);
    let start = work.offset;
    // All page issues precede data rows, so their saved IDs share this base across batches.
    let estimated_issue_start = work.page_issue_start.or_else(|| {
        read_state(|state| {
            state
                .get_model()
                .get_active_run()
                .map(|card| card.counts.issues)
        })
    });
    // Owner selection stays locked for the run. Read only the IDs in this bounded batch.
    let mut connect_events = BTreeMap::new();
    let mut event_bytes = 0usize;
    let single_row_budget =
        env.settings.processing_batch_max_bytes - env.settings.processing_batch_metadata_max_bytes;
    let event_reserve = env.settings.processing_batch_metadata_max_bytes / 2;
    while let Some(row) = buffer.rows.get(work.offset) {
        let mut count = 1;
        let connect_event_id = match row {
            ProposalPageRow::Ballot { neuron_id, .. } | ProposalPageRow::Neuron { neuron_id } => {
                *connect_events.entry(*neuron_id).or_insert_with(|| {
                    read_state(|state| state.get_model().neuron_connect_event(*neuron_id))
                })
            }
            _ => None,
        };
        let mut size = match row {
            ProposalPageRow::Proposal {
                proposal_id,
                record,
            } => {
                let mut record = record.clone();
                record.resolve_page_issues(estimated_issue_start);
                let mut issue_bytes = 0;
                if let Some(previous) = read_state(|state| {
                    state
                        .get_model()
                        .get_run_proposal(checkpoint.run_id, *proposal_id)
                }) {
                    if let Some(mut issue) = proposal_copy_issue(*proposal_id, &previous, &record) {
                        issue.limit_message(env.settings.error_message_max_bytes);
                        issue_bytes = issue.stored_size() * 2 + std::mem::size_of::<(u64, u64)>();
                        count += 1;
                    }
                    let (merged, conflict) = previous.merge(record);
                    record = merged;
                    if conflict && record.conflict_issue.is_none() {
                        record.conflict_issue = Some(u64::MAX);
                    }
                }
                CBor(record).to_bytes().len() + std::mem::size_of::<(u64, u64)>() + issue_bytes
            }
            ProposalPageRow::Ballot {
                proposal_id,
                neuron_id,
                record,
            } => {
                let mut record = record.clone();
                record.connect_event_id = connect_event_id;
                record.resolve_page_issues(estimated_issue_start);
                let mut issue_bytes = 0;
                if let Some(previous) = read_state(|state| {
                    state
                        .get_model()
                        .get_run_ballot(checkpoint.run_id, *proposal_id, *neuron_id)
                }) {
                    if let Some(mut issue) =
                        ballot_copy_issue(*proposal_id, *neuron_id, &previous, &record)
                    {
                        issue.limit_message(env.settings.error_message_max_bytes);
                        issue_bytes = issue.stored_size() * 2 + std::mem::size_of::<(u64, u64)>();
                        count += 1;
                    }
                    let (merged, conflict) = previous.merge(record);
                    record = merged;
                    if conflict && record.conflict_issue.is_none() {
                        record.conflict_issue = Some(u64::MAX);
                    }
                }
                CBor(record).to_bytes().len()
                    + std::mem::size_of::<(u64, (u64, u64))>()
                    + issue_bytes
            }
            ProposalPageRow::Issue(issue) | ProposalPageRow::TraversalIssue(issue) => {
                issue.stored_size() * 2 + std::mem::size_of::<(u64, u64)>()
            }
            ProposalPageRow::Neuron { .. } => 0,
        };
        if let ProposalPageRow::Ballot { neuron_id, .. } | ProposalPageRow::Neuron { neuron_id } =
            row
        {
            let mut neuron = read_state(|state| {
                state
                    .get_model()
                    .get_run_neuron(checkpoint.run_id, *neuron_id)
            })
            .unwrap_or_else(|| ballot_neuron(buffer.fetched_at, buffer.request, connect_event_id));
            // Reserve the full encoded address before a first insertion.
            neuron.discovery_source.get_or_insert(EventEntryRef {
                event_id: u64::MAX,
                entry_index: u64::MAX,
            });
            size += CBor(neuron).to_bytes().len() + std::mem::size_of::<(u64, u64)>();
            if matches!(row, ProposalPageRow::Ballot { .. }) {
                count += 1;
            }
        }
        let next_event_bytes = event_bytes + MAX_EFFECT_BYTES;
        // Keep the original reserve for a large first row, then charge additional effects to the same byte budget.
        let extra_effect_bytes = next_event_bytes.saturating_sub(event_reserve)
            - event_bytes.saturating_sub(event_reserve);
        if size > single_row_budget
            || next_event_bytes > APPLY_PAGE_EFFECTS_MAX_BYTES
            || !budget.take(count, size + extra_effect_bytes)
        {
            break;
        }
        event_bytes = next_event_bytes;
        work.offset += 1;
    }
    if budget.is_empty() && work.offset < buffer.rows.len() {
        return Err(model_error(
            env,
            "A proposal report row exceeds the local batch limit",
        ));
    }
    let page_applied = work.offset == buffer.rows.len();
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        state
            .get_model_mut()
            .update_run(now, checkpoint, |update| {
                let references = buffer.observations.references.borrow();
                let source = |index: usize| references[index];
                let count = work.offset - start;
                if count != 0 {
                    update.apply_input_rows(buffer.request, start, count, |update| {
                        buffer.rows[start..work.offset]
                            .iter()
                            .enumerate()
                            .map(|(offset, row)| match row {
                                ProposalPageRow::Proposal {
                                    proposal_id,
                                    record,
                                } => {
                                    let mut record = record.clone();
                                    record.resolve_page_issues(work.page_issue_start);
                                    update.apply_observed_proposal(
                                        *proposal_id,
                                        record,
                                        source(buffer.observations.proposals[proposal_id]),
                                        env.settings.error_message_max_bytes,
                                    )
                                }
                                ProposalPageRow::Ballot {
                                    proposal_id,
                                    neuron_id,
                                    record,
                                } => {
                                    let mut record = record.clone();
                                    record.resolve_page_issues(work.page_issue_start);
                                    record.connect_event_id = connect_events[neuron_id];
                                    update.apply_observed_ballot(
                                        *proposal_id,
                                        *neuron_id,
                                        record,
                                        ballot_neuron(
                                            buffer.fetched_at,
                                            buffer.request,
                                            connect_events[neuron_id],
                                        ),
                                        source(
                                            buffer.observations.ballots
                                                [&(*proposal_id, *neuron_id)],
                                        ),
                                        env.settings.error_message_max_bytes,
                                    )
                                }
                                ProposalPageRow::Neuron { neuron_id } => update
                                    .apply_ballot_neuron(
                                        *neuron_id,
                                        ballot_neuron(
                                            buffer.fetched_at,
                                            buffer.request,
                                            connect_events[neuron_id],
                                        ),
                                        source(buffer.observations.unassociated_neurons[neuron_id]),
                                    ),
                                ProposalPageRow::Issue(issue)
                                | ProposalPageRow::TraversalIssue(issue) => {
                                    let id = update.append_run_issue(
                                        issue.clone(),
                                        env.settings.error_message_max_bytes,
                                    );
                                    work.page_issue_start.get_or_insert(id);
                                    if matches!(row, ProposalPageRow::TraversalIssue(_)) {
                                        work.incomplete_issue.get_or_insert(id);
                                    }
                                    let index = start + offset;
                                    let sources = if let Some(sources) =
                                        buffer.observations.issues.get(index)
                                    {
                                        sources
                                    } else {
                                        &buffer.classification_issue_sources
                                            [index - buffer.observations.issues.len()]
                                    };
                                    PageRowEffect::ObservationIssue {
                                        issue_event_id: update.issue_event_id(id),
                                        sources: sources
                                            .iter()
                                            .map(|&index| source(index))
                                            .collect(),
                                    }
                                }
                            })
                            .collect()
                    });
                }
                if !page_applied {
                    update.set_input_position(RunPosition::FindProposals(work));
                } else {
                    let next = if buffer.empty || !buffer.cursor_valid {
                        None
                    } else {
                        Some(buffer.next_before.expect("Nonempty page has a cursor"))
                    };
                    update.complete_input_page(
                        buffer.request,
                        next.map(|before| InputCursor::Proposals {
                            before_proposal: Some(before),
                            page_size: work.page_size,
                        }),
                        work.incomplete_issue,
                    );
                    if let Some(before) = next {
                        work.before_proposal = Some(before);
                        work.request = None;
                        work.buffered = false;
                        work.offset = 0;
                        work.page_issue_start = None;
                        update.set_input_position(RunPosition::FindProposals(work));
                    } else {
                        assert!(
                            buffer.cursor_valid || work.incomplete_issue.is_some(),
                            "Invalid cursor needs an issue"
                        );
                        if buffer.empty && buffer.cursor_valid && work.incomplete_issue.is_none() {
                            update.mark_proposal_pages_complete(buffer.fetched_at);
                        }
                        begin_final_check(update, &mut work);
                    }
                }
                assert!(
                    update.metadata_size() <= env.settings.processing_batch_metadata_max_bytes / 2,
                    "Run metadata exceeds its reserved batch budget"
                );
            })?;
        if page_applied {
            state.get_model_mut().set_proposal_page_buffer(None);
        }
        Ok::<_, crate::model::runs::RunUpdateError>(())
    })
    .map_err(|error| model_error(env, error))?;
    Ok(ProcessingResult::Continue)
}

fn finish_loading(update: &mut RunUpdate<'_>, work: &ProposalLoadWork) {
    update.finish_input_load(
        RunStep::FindProposals {
            loaded: update.counts().proposals,
        },
        work.incomplete_issue,
    );
    update.set_input_position(RunPosition::PrepareActions { after_ballot: None });
}

fn begin_final_check(update: &mut RunUpdate<'_>, work: &mut ProposalLoadWork) {
    if work.incomplete_issue.is_some() {
        finish_loading(update, work);
        return;
    }
    work.request = None;
    work.buffered = false;
    work.offset = 0;
    work.page_issue_start = None;
    work.final_check = Some(ProposalFinalCheck::Proposals { after: None });
    update.save_input_position(RunPosition::FindProposals(work.clone()));
}

fn check_final_data(
    env: &Environment,
    checkpoint: RunCheckpoint,
    mut work: ProposalLoadWork,
) -> Result<ProcessingResult, ProcessingError> {
    let position = work
        .final_check
        .clone()
        .expect("Final data check has a position");
    let (issue, next) = match position {
        ProposalFinalCheck::Proposals { after } => {
            let rows = read_state(|state| {
                state.get_model().get_proposal_problem_inputs(
                    checkpoint.run_id,
                    after,
                    BatchBudget::PROPOSAL_APPLY_MAX_RECORDS,
                    BatchBudget::PROPOSAL_APPLY_MAX_BYTES,
                )
            });
            let mut issue = None;
            let mut checked = None;
            for (id, row) in &rows {
                checked = Some(*id);
                issue = row
                    .unresolved_issue()
                    .map_err(|error| model_error(env, error))?;
                if issue.is_some() {
                    break;
                }
            }
            (
                issue,
                checked
                    .map(|id| ProposalFinalCheck::Proposals { after: Some(id) })
                    .or(Some(ProposalFinalCheck::Ballots { after: None })),
            )
        }
        ProposalFinalCheck::Ballots { after } => {
            let rows = read_state(|state| {
                state.get_model().get_ballot_problem_inputs(
                    checkpoint.run_id,
                    after,
                    BatchBudget::PROPOSAL_APPLY_MAX_RECORDS,
                    BatchBudget::PROPOSAL_APPLY_MAX_BYTES,
                )
            });
            let mut issue = None;
            let mut checked = None;
            for (id, row) in &rows {
                checked = Some(*id);
                issue = row
                    .unresolved_issue()
                    .map_err(|error| model_error(env, error))?;
                if issue.is_some() {
                    break;
                }
            }
            (
                issue,
                checked.map(|id| ProposalFinalCheck::Ballots { after: Some(id) }),
            )
        }
    };
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        state.get_model_mut().update_run(now, checkpoint, |update| {
            let check_complete = next.is_none();
            if let Some(next) = next {
                work.final_check = Some(next);
                update.save_input_position(RunPosition::FindProposals(work.clone()));
            }
            if let Some(issue_id) = issue {
                work.incomplete_issue = Some(issue_id);
                finish_loading(update, &work);
            } else if check_complete {
                finish_loading(update, &work);
            }
            assert!(
                update.metadata_size() <= env.settings.processing_batch_metadata_max_bytes / 2,
                "Run metadata exceeds its reserved batch budget"
            );
        })
    })
    .map_err(|error| model_error(env, error))?;
    Ok(ProcessingResult::Continue)
}
