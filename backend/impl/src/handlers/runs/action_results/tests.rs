use super::*;
use crate::test_environment::{canister, environment};
use contract_canister_api::types::storage::FallbackVote;

fn vote() -> RequestKind {
    RequestKind::RegisterVote {
        neuron_id: 42,
        proposal_id: 9,
        vote: FallbackVote::No,
        deadline_timestamp_seconds: Some(100),
    }
}

fn governance_error(
    part: ActionPart,
    request: &RequestKind,
    code: i32,
    message: &str,
) -> ActionFailure {
    classify_reply(
        &environment(),
        part,
        RequestAttempt {
            request_id: 7,
            attempt: 2,
        },
        request,
        Ok(wire::Response {
            command: Some(wire::ResponseCommand::Error(wire::GovernanceError {
                error_type: code,
                error_message: message.to_owned(),
            })),
        }),
        10,
    )
    .expect("expected a Governance error")
}

#[test]
fn a_neuron_without_a_ballot_does_not_lose_its_hotkey() {
    let failure = governance_error(
        ActionPart::Voting,
        &vote(),
        wire::NOT_AUTHORIZED,
        "Neuron not authorized to vote on proposal.",
    );
    assert!(failure.skip.is_none());
    assert!(failure.sent && !failure.retryable && !failure.effect_unknown);
    assert_eq!(
        failure.issue.governance_error_type,
        Some(wire::NOT_AUTHORIZED)
    );
}

#[test]
fn already_voted_skips_the_action_without_retrying() {
    let failure = governance_error(
        ActionPart::Voting,
        &vote(),
        wire::NEURON_ALREADY_VOTED,
        "Neuron already voted",
    );
    assert!(matches!(
        failure.skip,
        Some(RequestSkipReason::AlreadyVoted)
    ));
    assert!(!failure.retryable);
}

#[test]
fn vote_permission_loss_requires_both_the_expected_code_and_reason() {
    let reason = "Caller is not authorized to vote for neuron.";
    let denied = governance_error(ActionPart::Voting, &vote(), wire::NOT_AUTHORIZED, reason);
    assert!(matches!(
        denied.skip,
        Some(RequestSkipReason::PermissionLost)
    ));
    let unavailable = governance_error(ActionPart::Voting, &vote(), wire::UNAVAILABLE, reason);
    assert!(unavailable.skip.is_none() && unavailable.retryable);
    let other_reason = governance_error(
        ActionPart::Voting,
        &vote(),
        wire::NOT_AUTHORIZED,
        "Another refusal",
    );
    assert!(other_reason.skip.is_none() && !other_reason.retryable);
}

#[test]
fn refresh_permission_loss_is_specific_to_this_caller_and_neuron() {
    let refresh = RequestKind::RefreshVotingPower { neuron_id: 42 };
    let reason = |principal, id| {
        format!("The caller ({principal}) is not authorized to refresh the voting power of neuron {id}.")
    };
    let denied = governance_error(
        ActionPart::Refresh,
        &refresh,
        wire::NOT_AUTHORIZED,
        &reason(canister(), 42),
    );
    assert!(matches!(
        denied.skip,
        Some(RequestSkipReason::PermissionLost)
    ));
    for other in [
        reason(canister(), 43),
        reason(candid::Principal::anonymous(), 42),
    ] {
        assert!(
            governance_error(ActionPart::Refresh, &refresh, wire::NOT_AUTHORIZED, &other)
                .skip
                .is_none()
        );
    }
}

#[test]
fn unexpected_success_variant_preserves_the_unknown_effect() {
    let failure = classify_reply(
        &environment(),
        ActionPart::Refresh,
        RequestAttempt {
            request_id: 7,
            attempt: 1,
        },
        &RequestKind::RefreshVotingPower { neuron_id: 42 },
        Ok(wire::Response {
            command: Some(wire::ResponseCommand::RegisterVote {}),
        }),
        10,
    )
    .unwrap();
    assert!(matches!(
        failure.source,
        FailureSource::Transport(FailureKind::DecodeFailed)
    ));
    assert!(failure.sent && failure.effect_unknown && !failure.retryable);
}
