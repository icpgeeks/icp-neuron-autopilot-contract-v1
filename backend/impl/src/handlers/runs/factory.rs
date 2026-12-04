use crate::model::run_data::RunPosition;

use super::{processor::Processor, states};

pub fn get_processor<'a>(position: &RunPosition) -> Option<Processor<'a>> {
    match position {
        RunPosition::FindNeurons(_) => Some(Box::new(|env, checkpoint, _| {
            Box::pin(states::find_neurons::process(env, checkpoint))
        })),
        RunPosition::LoadVotingPowerRules { .. } => Some(Box::new(|env, checkpoint, _| {
            Box::pin(states::load_voting_power_rules::process(env, checkpoint))
        })),
        RunPosition::FindProposals(_) => Some(Box::new(|env, checkpoint, _| {
            Box::pin(states::find_proposals::process(env, checkpoint))
        })),
        RunPosition::PrepareActions { .. } => Some(Box::new(|env, checkpoint, _| {
            Box::pin(states::prepare_actions::process(env, checkpoint))
        })),
        RunPosition::CastFallbackVotes => Some(Box::new(|env, checkpoint, abort| {
            Box::pin(states::cast_fallback_votes::process(env, checkpoint, abort))
        })),
        RunPosition::PrepareRefresh { .. } => Some(Box::new(|env, checkpoint, _| {
            Box::pin(states::prepare_refresh::process(env, checkpoint))
        })),
        RunPosition::RefreshVotingPower => Some(Box::new(|env, checkpoint, abort| {
            Box::pin(states::refresh_voting_power::process(
                env, checkpoint, abort,
            ))
        })),
        RunPosition::SaveReport => Some(Box::new(|env, checkpoint, _| {
            Box::pin(states::save_report::process(env, checkpoint))
        })),
    }
}
