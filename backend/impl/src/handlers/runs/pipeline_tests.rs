use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::Duration,
};

use candid::{decode_args, decode_one, encode_one, CandidType, Deserialize};
use common_canister_impl::components::{
    nns::api::{ListNeurons, ListNeuronsResponse, Neuron, NeuronId},
    time::Time,
    timer::Timer,
};
use common_canister_types::{DelayedTimestampMillis, TimestampMillis, TimestampNanos};
use contract_canister_api::types::{
    neuron_selection::{ChangeNeuronSelectionArgs, NeuronSelectionAction},
    report::{
        ReportAttemptOutcome, ReportDecision, ReportRecordKey, ReportRequestOutcome,
        RunReportRecord,
    },
    storage::{RunOrigin, RunOutcome, RunPartOutcome, RunPartState, RunStep},
};
use futures::{executor::block_on, future::AbortHandle};
use ic_cdk_timers::TimerId;

use crate::{
    components::{
        governance::{actions, call::TEST_TRANSPORT, economics, proposals},
        Settings,
    },
    model::ContractModel,
    state::CanisterState,
    test_environment::{canister, environment},
};

use super::{
    factory::get_processor,
    processor::{self, ProcessingResult},
};

const NOW: u64 = 1_000_000;
const NEURON: u64 = 7;
const PROPOSAL: u64 = 99;
const RETRY_DELAY: u64 = 20;

struct Clock(Arc<AtomicU64>);

impl Time for Clock {
    fn get_current_unix_epoch_time_nanos(&self) -> TimestampNanos {
        u128::from(self.get_current_unix_epoch_time_millis()) * 1_000_000
    }

    fn get_current_unix_epoch_time_millis(&self) -> TimestampMillis {
        self.0.load(Relaxed)
    }

    fn get_delayed_time_millis(&self, time: TimestampMillis) -> DelayedTimestampMillis {
        DelayedTimestampMillis {
            time,
            delay: time.saturating_sub(self.0.load(Relaxed)),
        }
    }

    fn get_delayed_time_by_delay_millis(&self, delay: TimestampMillis) -> DelayedTimestampMillis {
        DelayedTimestampMillis {
            time: self.0.load(Relaxed) + delay,
            delay,
        }
    }
}

struct StepTimer {
    in_step: AtomicBool,
    clock: Arc<AtomicU64>,
}

impl Timer for StepTimer {
    fn clear_timer(&self, _: TimerId) {}

    fn set_timer(&self, delay: Duration, callback: Box<dyn Fn()>) -> Option<TimerId> {
        // The driver invokes processor stages directly. Action wakeups inside a stage
        // still have to resume the actual handler after advancing its clock.
        if self.in_step.load(Relaxed) {
            self.clock.fetch_add(delay.as_millis() as u64, Relaxed);
            callback();
            Some(TimerId::default())
        } else {
            None
        }
    }
}

#[derive(CandidType, Deserialize)]
struct ProposalPageRequest {
    before_proposal: Option<proposals::ProposalId>,
    include_reward_status: Vec<i32>,
}

#[derive(CandidType, Deserialize)]
enum Target {
    NeuronId(NeuronId),
}

#[derive(CandidType, Deserialize)]
enum Command {
    RegisterVote {
        proposal: Option<NeuronId>,
        vote: i32,
    },
    RefreshVotingPower {},
}

#[derive(CandidType, Deserialize)]
struct ManageRequest {
    id: Option<NeuronId>,
    neuron_id_or_subaccount: Option<Target>,
    command: Option<Command>,
}

struct Fixture {
    clock: Arc<AtomicU64>,
    retry_vote: bool,
    proposal_cursors: Vec<Option<u64>>,
    votes: Vec<u64>,
    refreshes: usize,
}

impl Fixture {
    fn receive(&mut self, settings: &Settings, method: &str, args: &[u8]) -> Vec<u8> {
        assert_eq!(
            settings.governance_canister_id.to_text(),
            common_canister_impl::components::nns::api::NNS_GOVERNANCE_CANISTER_ID
        );
        match method {
            proposals::METHOD => {
                let request: ProposalPageRequest = decode_one(args).unwrap();
                assert_eq!(request.include_reward_status, [proposals::ACCEPT_VOTES]);
                let before = request.before_proposal.map(|id| id.id);
                self.proposal_cursors.push(before);
                let proposal_info = match before {
                    None => vec![proposals::ProposalInfo {
                        id: Some(proposals::ProposalId { id: PROPOSAL }),
                        status: 1,
                        reward_status: proposals::ACCEPT_VOTES,
                        deadline_timestamp_seconds: Some(NOW / 1_000 + 60),
                        proposal: None,
                        ballots: vec![(
                            NEURON,
                            proposals::Ballot {
                                vote: proposals::VOTE_UNSPECIFIED,
                                voting_power: 10,
                            },
                        )],
                    }],
                    Some(PROPOSAL) => vec![],
                    _ => panic!("Unexpected proposal cursor {before:?}"),
                };
                encode_one(proposals::ListProposalInfoResponse { proposal_info }).unwrap()
            }
            "list_neurons" => {
                let request: ListNeurons = decode_one(args).unwrap();
                assert_eq!(request.neuron_ids, [NEURON]);
                assert!(!request.include_neurons_readable_by_caller);
                assert_eq!(request.include_empty_neurons_readable_by_caller, Some(false));
                assert_eq!(request.include_public_neurons_in_full_neurons, Some(false));
                assert!(request.neuron_subaccounts.is_none());
                assert_eq!(request.page_number, Some(0));
                assert_eq!(request.page_size, Some(1));
                encode_one(ListNeuronsResponse {
                    neuron_infos: vec![],
                    full_neurons: vec![connected_neuron()],
                    total_pages_available: Some(1),
                })
                .unwrap()
            }
            economics::METHOD => {
                decode_args::<()>(args).unwrap();
                encode_one(economics::NetworkEconomics {
                    voting_power_economics: Some(economics::VotingPowerEconomics {
                        start_reducing_voting_power_after_seconds: Some(600),
                    }),
                })
                .unwrap()
            }
            actions::METHOD => {
                let request: ManageRequest = decode_one(args).unwrap();
                assert!(request.id.is_none());
                let Target::NeuronId(neuron) = request.neuron_id_or_subaccount.unwrap();
                assert_eq!(neuron.id, NEURON);
                let command = match request.command.unwrap() {
                    Command::RegisterVote { proposal, vote } => {
                        assert_eq!(proposal.unwrap().id, PROPOSAL);
                        assert_eq!(vote, proposals::VOTE_NO);
                        self.votes.push(self.clock.load(Relaxed));
                        if self.retry_vote && self.votes.len() == 1 {
                            actions::ResponseCommand::Error(actions::GovernanceError {
                                error_type: actions::UNAVAILABLE,
                                error_message: "Temporary Governance refusal".to_owned(),
                            })
                        } else {
                            actions::ResponseCommand::RegisterVote {}
                        }
                    }
                    Command::RefreshVotingPower {} => {
                        self.refreshes += 1;
                        actions::ResponseCommand::RefreshVotingPower {}
                    }
                };
                encode_one(actions::Response {
                    command: Some(command),
                })
                .unwrap()
            }
            _ => panic!("Unexpected Governance method {method}"),
        }
    }
}

fn connected_neuron() -> Neuron {
    Neuron {
        id: Some(NeuronId { id: NEURON }),
        voting_power_refreshed_timestamp_seconds: Some(100),
        hot_keys: vec![canister()],
        controller: Some(canister()),
        cached_neuron_stake_e8s: 100_000_000,
        staked_maturity_e8s_equivalent: None,
        recent_ballots: vec![],
        kyc_verified: false,
        potential_voting_power: None,
        neuron_type: None,
        not_for_profit: false,
        maturity_e8s_equivalent: 0,
        deciding_voting_power: None,
        eight_year_gang_bonus_base_e8s: None,
        created_timestamp_seconds: 0,
        auto_stake_maturity: None,
        aging_since_timestamp_seconds: 0,
        account: Default::default(),
        joined_community_fund_timestamp_seconds: None,
        dissolve_state: None,
        followees: vec![],
        neuron_fees_e8s: 0,
        visibility: None,
        transfer: None,
        known_neuron_data: None,
        spawn_at_timestamp_seconds: None,
    }
}

struct RestoreState;

impl Drop for RestoreState {
    fn drop(&mut self) {
        TEST_TRANSPORT.with_borrow_mut(|slot| slot.take());
        crate::take_state();
    }
}

fn run_pipeline(retry_vote: bool) {
    let clock = Arc::new(AtomicU64::new(NOW));
    let timer = Rc::new(StepTimer {
        in_step: AtomicBool::new(false),
        clock: clock.clone(),
    });
    let mut env = environment();
    env.time = Rc::new(Clock(clock.clone()));
    env.timer = timer.clone();
    env.settings.action_concurrency = 1;
    env.settings.governance_retry_delays_millis = vec![RETRY_DELAY];

    let fixture = Rc::new(RefCell::new(Fixture {
        clock: clock.clone(),
        retry_vote,
        proposal_cursors: vec![],
        votes: vec![],
        refreshes: 0,
    }));
    TEST_TRANSPORT.with_borrow_mut(|slot| {
        let fixture = fixture.clone();
        assert!(slot
            .replace(Box::new(move |settings, method, args| {
                fixture.borrow_mut().receive(settings, method, args)
            }))
            .is_none());
    });

    let owner = canister();
    let mut model = ContractModel::open();
    model.activate(owner, NOW - 1, &crate::test_environment::settings_with_first_run_delay(60_001));
    model
        .change_neuron_selection(
            owner,
            NOW,
            ChangeNeuronSelectionArgs {
                neuron_id: NEURON,
                selection_version: 0,
            },
            NeuronSelectionAction::Connect,
        )
        .unwrap();
    model.set_health_timer(Some(TimerId::default()));
    crate::init_state(CanisterState::new(env, model));
    let _restore = RestoreState;
    let env = crate::get_env();

    let start =
        crate::mutate_state(|state| processor::start_run(state, RunOrigin::Manual)).unwrap();
    let (abort, _) = AbortHandle::new_pair();
    let mut scheduled = Vec::new();
    for _ in 0..100 {
        let Some(run) = crate::read_state(|state| state.get_model().get_active_run()) else {
            break;
        };
        let checkpoint = run.checkpoint().unwrap();
        let process = get_processor(&run.work.unwrap().position).unwrap();
        timer.in_step.store(true, Relaxed);
        let result = block_on(process(&env, checkpoint, &abort)).unwrap();
        timer.in_step.store(false, Relaxed);
        match result {
            ProcessingResult::Continue => {}
            ProcessingResult::Schedule { scheduled_time } => {
                assert!(scheduled_time > clock.load(Relaxed));
                scheduled.push(scheduled_time);
                clock.store(scheduled_time, Relaxed);
            }
            ProcessingResult::Stale => panic!("The current run stage must be live"),
        }
    }

    let fixture = fixture.borrow();
    assert_eq!(fixture.proposal_cursors, [None, Some(PROPOSAL)]);
    assert_eq!(fixture.refreshes, 1);
    if retry_vote {
        assert_eq!(fixture.votes.len(), 2);
        assert_eq!(scheduled, [fixture.votes[0] + RETRY_DELAY]);
        assert!(fixture.votes[1] >= scheduled[0]);
    } else {
        assert_eq!(fixture.votes.len(), 1);
        assert!(scheduled.is_empty());
    }

    crate::read_state(|state| {
        let model = state.get_model();
        assert!(model.get_active_run().is_none(), "Run did not close");
        let runs = model.get_runs();
        let report = runs
            .report_summary(&runs.get(start.run_id).unwrap())
            .unwrap();
        assert!(matches!(report.run.outcome, RunOutcome::Success));
        assert!(matches!(report.last_step, RunStep::SaveReport));
        assert_eq!(report.counts.connected_count, 1);
        assert_eq!(report.counts.proposals, 1);
        for part in [
            &report.run.action_results.voting,
            &report.run.action_results.refresh,
        ] {
            assert!(matches!(
                part.state,
                RunPartState::Finished(RunPartOutcome::Success)
            ));
            assert_eq!(part.progress.succeeded, 1);
            assert_eq!(part.failed, 0);
            assert_eq!(part.unknown, 0);
        }

        let record = |key| runs.report_record(start.run_id, key).unwrap();
        let RunReportRecord::Ballot(ballot) = record(ReportRecordKey::Ballot {
            proposal_id: PROPOSAL,
            neuron_id: NEURON,
        }) else {
            panic!("Expected a saved ballot")
        };
        let RunReportRecord::Neuron(neuron) = record(ReportRecordKey::Neuron { neuron_id: NEURON })
        else {
            panic!("Expected a saved neuron")
        };
        let ReportDecision::Required {
            request_id: vote_request,
            ..
        } = ballot.decision
        else {
            panic!("Expected a required vote")
        };
        let ReportDecision::Required {
            request_id: refresh_request,
            ..
        } = neuron.refresh_decision
        else {
            panic!("Expected a required refresh")
        };
        assert_eq!(neuron.successful_vote_request, Some(vote_request));
        for request_id in [vote_request, refresh_request] {
            assert!(matches!(
                record(ReportRecordKey::Request { request_id }),
                RunReportRecord::Request(request) if matches!(request.outcome, ReportRequestOutcome::Succeeded)
            ));
        }
        let outcome = |attempt| {
            let RunReportRecord::Attempt(attempt) = record(ReportRecordKey::Attempt {
                request_id: vote_request,
                attempt,
            }) else {
                panic!("Expected a saved voting attempt")
            };
            attempt.outcome
        };
        if retry_vote {
            let ReportAttemptOutcome::GovernanceError { issue_id } = outcome(1) else {
                panic!("The transient failure must be retained")
            };
            assert!(matches!(
                record(ReportRecordKey::Issue {issue_id}),
                RunReportRecord::Issue(issue) if issue.governance_error_type == Some(actions::UNAVAILABLE)
            ));
            assert!(matches!(outcome(2), ReportAttemptOutcome::Succeeded));
        } else {
            assert!(matches!(outcome(1), ReportAttemptOutcome::Succeeded));
        }
    });
}

#[test]
fn a_manual_run_persists_the_vote_and_refresh_in_its_finished_report() {
    run_pipeline(false);
}

#[test]
fn a_manual_run_retries_a_transient_vote_refusal_and_keeps_both_attempts_in_its_report() {
    run_pipeline(true);
}
