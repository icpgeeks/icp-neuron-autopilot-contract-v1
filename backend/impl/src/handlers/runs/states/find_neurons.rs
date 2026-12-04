use common_canister_impl::stable_structures::CBor;
use contract_canister_api::types::{
    events::{EventEntryRef, PageRowEffect, ReadRequestParameters},
    neuron::NeuronPageIssueKind,
    storage::{ProcessingError, RunStep},
};
use ic_stable_structures::Storable;

use crate::{
    components::{
        governance::{call::FailureKind, connected},
        Environment,
    },
    handlers::runs::{
        batch::BatchBudget,
        processor::ProcessingResult,
        requests::{execute_read, model_error, ReadOutcome},
    },
    model::{
        run_data::*,
        runs::{NeuronIssueScan, RunUpdate},
    },
    mutate_state, read_state,
};

pub async fn process(
    env: &Environment,
    checkpoint: RunCheckpoint,
) -> Result<ProcessingResult, ProcessingError> {
    let work = read_state(|state| state.get_model().get_active_run()).and_then(|card| {
        if card.checkpoint() != Some(checkpoint) {
            return None;
        }
        match card.work?.position {
            RunPosition::FindNeurons(work) => Some(work),
            _ => None,
        }
    });
    let Some(mut work) = work else {
        return Ok(ProcessingResult::Stale);
    };
    if let Some(cursor) = work.final_issue_scan {
        return check_final_issues(env, checkpoint, work, cursor);
    }
    if work.buffered {
        let buffer = read_state(|state| state.get_model().get_neuron_page_buffer())
            .filter(|buffer| {
                buffer.run_id == checkpoint.run_id
                    && work.request.is_some_and(|request| {
                        request.request_id == buffer.request.request_id
                            && request.attempt == buffer.request.attempt
                    })
            })
            .ok_or_else(|| model_error(env, "Buffered neuron response is unavailable"))?;
        if buffer.observation_refs.borrow().len() < buffer.page.observations.len() {
            return observe_page(env, checkpoint, &buffer);
        }
        return apply_page(env, checkpoint, work, &buffer);
    }
    let now = env.time.get_current_unix_epoch_time_millis();
    let Some(request) = work.request else {
        if work.connected.pending.is_empty() {
            let limit = env.settings.neurons_page_size.min(connected::MAX_BATCH_SIZE);
            let ids = read_state(|state| {
                state.get_model().connected_ids_after(work.connected.after, limit as usize)
            });
            // An empty selection and an exhausted selection finish through the same step.
            if ids.is_empty() {
                mutate_state(|state| {
                    state.get_model_mut().update_run(now, checkpoint, |update| {
                        finish_or_scan(update, work);
                    })
                })
                .map_err(|error| model_error(env, error))?;
                return Ok(ProcessingResult::Continue);
            }
            work.connected.pending.push(ids);
        }
        let ids = work
            .connected
            .pending
            .last()
            .expect("Connected batch has no IDs");
        work.cursor.page_size = ids.len() as u64;
        let parameters = ReadRequestParameters::NeuronPage(connected::parameters(ids.clone()));
        mutate_state(|state| {
            state.get_model_mut().update_run(now, checkpoint, |update| {
                work.request = Some(update.prepare_read(now, parameters));
                update.set_neuron_load(LoadResult::Loading);
                update.save_input_position(RunPosition::FindNeurons(work));
            })
        })
        .map_err(|error| model_error(env, error))?;
        return Ok(ProcessingResult::Continue);
    };
    match execute_read::<connected::Response>(env, checkpoint, request).await? {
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
                    update.save_input_position(RunPosition::FindNeurons(work));
                })
            })
            .map_err(|error| model_error(env, error))?;
            Ok(ProcessingResult::Schedule {
                scheduled_time: retry_at,
            })
        }
        ReadOutcome::Succeeded { checkpoint, value } => {
            let fetched_at = env.time.get_current_unix_epoch_time_millis();
            let ids = work
                .connected
                .pending
                .last()
                .expect("Connected request has no IDs");
            let page = connected::observe(&env.settings, ids, value, fetched_at, env.ic.get_canister());
            let total_rows = page.selected_positions.len()
                + page.issues.len()
                + usize::from(page.continuation_error.is_some());
            // One response is bounded by the transport byte/decode limits. Only compact metadata is
            // written here; report rows are applied below in separately bounded timer invocations.
            work.buffered = true;
            work.offset = 0;
            mutate_state(|state| {
                state
                    .get_model_mut()
                    .update_run(fetched_at, checkpoint, |update| {
                        update.receive_input_page(
                            request,
                            page.observations.len(),
                            total_rows,
                            page.total_pages_available,
                        );
                        update.set_input_position(RunPosition::FindNeurons(work));
                    })?;
                state
                    .get_model_mut()
                    .set_neuron_page_buffer(Some(BufferedNeuronPage {
                        run_id: checkpoint.run_id,
                        request,
                        fetched_at,
                        page,
                        observation_refs: Default::default(),
                    }));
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
            let split = failure.kind == FailureKind::ResponseTooLarge
                && work.connected.pending.last().is_some_and(|ids| ids.len() > 1);
            if !split {
                work.incomplete_issue.get_or_insert(issue_id);
            }
            work.connected.finish_part(split);
            work.request = None;
            mutate_state(|state| {
                state.get_model_mut().update_run(now, checkpoint, |update| {
                    update.save_input_position(RunPosition::FindNeurons(work));
                })
            })
            .map_err(|error| model_error(env, error))?;
            Ok(ProcessingResult::Continue)
        }
    }
}

enum PageRow {
    Neuron(u64, NeuronRecord, EventEntryRef),
    Issue {
        issue: RunIssue,
        kind: Option<NeuronPageIssueKind>,
    },
}

fn observe_page(
    env: &Environment,
    checkpoint: RunCheckpoint,
    buffer: &BufferedNeuronPage,
) -> Result<ProcessingResult, ProcessingError> {
    let start = buffer.observation_refs.borrow().len();
    let mut budget = BatchBudget::new(&env.settings);
    let entries: Vec<_> = buffer.page.observations[start..]
        .iter()
        .take_while(|entry| budget.take(1, CBor((*entry).clone()).to_bytes().len()))
        .cloned()
        .collect();
    if entries.is_empty() {
        return Err(model_error(
            env,
            "A neuron observation exceeds the local batch limit",
        ));
    }
    let count = entries.len();
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        state.get_model_mut().update_run(now, checkpoint, |update| {
            let event_id = update.observe_neurons(buffer.request, buffer.fetched_at, entries);
            buffer
                .observation_refs
                .borrow_mut()
                .extend((0..count).map(|index| EventEntryRef {
                    event_id,
                    entry_index: index as u64,
                }));
        })
    })
    .map_err(|error| model_error(env, error))?;
    Ok(ProcessingResult::Continue)
}

fn apply_page(
    env: &Environment,
    checkpoint: RunCheckpoint,
    mut work: NeuronLoadWork,
    buffer: &BufferedNeuronPage,
) -> Result<ProcessingResult, ProcessingError> {
    let start = work.offset;
    let observation_refs = buffer.observation_refs.borrow();
    let page = &buffer.page;
    let source = Some((buffer.request.request_id, buffer.request.attempt));
    let record_count = page.selected_positions.len() + page.issues.len();
    let total = record_count + usize::from(page.continuation_error.is_some());
    let mut rows = vec![];
    // Reserve room inside the same byte limit for the card and its compact progress event.
    let metadata_budget = env.settings.processing_batch_metadata_max_bytes;
    let mut budget = BatchBudget::new(&env.settings);
    let now = env.time.get_current_unix_epoch_time_millis();
    while work.offset < total && rows.len() < env.settings.processing_batch_max_records {
        let index = work.offset;
        let row = if let Some(&position) = page.selected_positions.get(index) {
            let observation = &page.observations[position];
            let id = observation.neuron_id.expect("Selected neuron has no ID");
            let full = observation.full.as_ref().map(|neuron| RefreshNeuronData {
                fetched_at: buffer.fetched_at,
                source_attempt: source.expect("Page has a source"),
                controller: neuron.controller,
                canister_is_hotkey: neuron.canister_is_hotkey,
                voting_power_refreshed_timestamp_seconds: neuron
                    .voting_power_refreshed_timestamp_seconds,
            });
            PageRow::Neuron(
                id,
                NeuronRecord {
                    connect_event_id: read_state(|state| {
                        state.get_model().neuron_connect_event(id)
                    }),
                    found_in_neuron_page: true,
                    found_in_ballot: false,
                    first_seen_at: Some(buffer.fetched_at),
                    first_source_attempt: source,
                    discovery_source: None,
                    successful_vote_request: None,
                    permission_lost_issue: None,
                    refresh_decision: None,
                    full,
                },
                observation_refs[position],
            )
        } else if index < record_count {
            let item = &page.issues[index - page.selected_positions.len()];
            let scope = match (item.issue.neuron_id, item.kind) {
                (Some(neuron_id), NeuronPageIssueKind::Input(problem)) => {
                    IssueScope::NeuronInput { neuron_id, problem }
                }
                (Some(neuron_id), _) => IssueScope::Neuron { neuron_id },
                (None, _) => IssueScope::Request {
                    request_id: buffer.request.request_id,
                    attempt: Some(buffer.request.attempt),
                },
            };
            let mut record = RunIssue {
                time: buffer.fetched_at,
                scope,
                source_attempt: source,
                reject_code: None,
                governance_error_type: None,
                message: item.issue.message.clone(),
                truncated: false,
            };
            record.limit_message(env.settings.error_message_max_bytes);
            PageRow::Issue {
                issue: record,
                kind: Some(item.kind),
            }
        } else {
            let error = page
                .continuation_error
                .as_ref()
                .expect("Continuation issue exists");
            PageRow::Issue {
                kind: None,
                issue: RunIssue {
                    time: buffer.fetched_at,
                    scope: IssueScope::Request {
                        request_id: buffer.request.request_id,
                        attempt: Some(buffer.request.attempt),
                    },
                    source_attempt: source,
                    reject_code: error.reject_code,
                    governance_error_type: None,
                    message: error.message.clone(),
                    truncated: error.truncated,
                },
            }
        };
        let size = match &row {
            PageRow::Neuron(id, record, observed) => {
                let effect = PageRowEffect::Neuron {
                    neuron_id: *id,
                    observed: *observed,
                    selected_full: Some(EventEntryRef {
                        event_id: u64::MAX,
                        entry_index: u64::MAX,
                    }),
                    inserted: true,
                    detection_changed: true,
                    full_changed: true,
                };
                let mut sized_record = record.clone();
                sized_record.discovery_source = Some(*observed);
                CBor(sized_record).to_bytes().len() * 2
                    + CBor(effect).to_bytes().len()
                    + 2 * std::mem::size_of::<(u64, u64, u64, u64)>()
            }
            PageRow::Issue { issue, .. } => issue.stored_size() * 2 + 128,
        } + std::mem::size_of::<(u64, u64)>();
        if !budget.take(1, size) {
            break;
        }
        rows.push(row);
        work.offset += 1;
    }
    if rows.is_empty() && work.offset < total {
        return Err(model_error(
            env,
            "A report row exceeds the local batch limit",
        ));
    }
    let page_applied = work.offset == total;
    mutate_state(|state| {
        state
            .get_model_mut()
            .update_run(now, checkpoint, |update| {
                let mut continuation_issue_id = None;
                if !rows.is_empty() {
                    update.apply_input_rows(buffer.request, start, rows.len(), |update| {
                        rows.into_iter()
                            .map(|row| match row {
                                PageRow::Neuron(id, record, observed) => update
                                    .apply_observed_neuron(
                                        id,
                                        record,
                                        observed,
                                        env.ic.get_canister(),
                                        now,
                                    ),
                                PageRow::Issue { issue, kind } => {
                                    let id = update.append_run_issue(
                                        issue,
                                        env.settings.error_message_max_bytes,
                                    );
                                    match kind {
                                        None => continuation_issue_id = Some(id),
                                        Some(NeuronPageIssueKind::InvalidRecords) => {
                                            work.incomplete_issue.get_or_insert(id);
                                        }
                                        Some(NeuronPageIssueKind::Input(_)) => {
                                            work.first_issue.get_or_insert(id);
                                            work.first_input_issue.get_or_insert(id);
                                        }
                                        Some(NeuronPageIssueKind::Diagnostic) => {}
                                    }
                                    PageRowEffect::Issue {
                                        issue_event_id: update.issue_event_id(id),
                                    }
                                }
                            })
                            .collect()
                    });
                }
                if !page_applied {
                    update.set_input_position(RunPosition::FindNeurons(work));
                    assert!(
                        update.metadata_size() <= metadata_budget / 2,
                        "Run metadata exceeds its reserved batch budget"
                    );
                    return;
                }
                work.buffered = false;
                work.offset = 0;
                work.request = None;
                let page_issue = continuation_issue_id
                    .or(work.incomplete_issue)
                    .or(work.first_issue.take());
                update.complete_input_page(buffer.request, None, page_issue);
                if let Some(issue_id) = continuation_issue_id {
                    work.incomplete_issue.get_or_insert(issue_id);
                }
                work.connected.finish_part(false);
                update.set_input_position(RunPosition::FindNeurons(work));
                assert!(
                    update.metadata_size() <= metadata_budget / 2,
                    "Run metadata exceeds its reserved batch budget"
                );
            })?;
        if page_applied {
            state.get_model_mut().set_neuron_page_buffer(None);
        }
        Ok::<_, crate::model::runs::RunUpdateError>(())
    })
    .map_err(|error| model_error(env, error))?;
    Ok(ProcessingResult::Continue)
}

fn finish_or_scan(update: &mut RunUpdate<'_>, mut work: NeuronLoadWork) {
    let counts = update.counts();
    if work.incomplete_issue.is_none()
        && (counts.full_neurons < counts.neuron_page_ids || counts.invalid_full_neurons > 0)
    {
        let after = work.first_input_issue.and_then(|id| id.checked_sub(1));
        work.final_issue_scan = Some(NeuronIssueCursor { after });
        update.save_neuron_issue_scan(work);
    } else {
        finish_loading(update, work.incomplete_issue);
    }
}

fn check_final_issues(
    env: &Environment,
    checkpoint: RunCheckpoint,
    mut work: NeuronLoadWork,
    cursor: NeuronIssueCursor,
) -> Result<ProcessingResult, ProcessingError> {
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        state.get_model_mut().update_run(now, checkpoint, |update| {
            match update.scan_neuron_input_issues(
                cursor.after,
                env.settings.processing_batch_max_records,
                env.settings.processing_batch_max_bytes
                    - env.settings.processing_batch_metadata_max_bytes,
            ) {
                NeuronIssueScan::Found(id) => finish_loading(update, Some(id)),
                NeuronIssueScan::ContinueAfter(id) => {
                    work.final_issue_scan = Some(NeuronIssueCursor { after: Some(id) });
                    update.save_neuron_issue_scan(work);
                }
                NeuronIssueScan::Exhausted => {
                    let id = update.append_run_issue(
                        RunIssue {
                            time: now,
                            scope: IssueScope::Processor,
                            source_attempt: None,
                            reject_code: None,
                            governance_error_type: None,
                            message: "Neuron data remains incomplete".into(),
                            truncated: false,
                        },
                        env.settings.error_message_max_bytes,
                    );
                    finish_loading(update, Some(id));
                }
            }
        })
    })
    .map_err(|error| model_error(env, error))?;
    Ok(ProcessingResult::Continue)
}

fn finish_loading(update: &mut RunUpdate<'_>, issue: Option<u64>) {
    update.finish_input_load(
        RunStep::FindNeurons {
            loaded: update.counts().connected_full_neurons,
        },
        issue,
    );
    update.set_input_position(RunPosition::LoadVotingPowerRules {
        request: None,
        after_neuron: None,
    });
}
