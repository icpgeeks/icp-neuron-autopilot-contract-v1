import {nonNullish} from '@dfinity/utils';
import {i18} from 'frontend/src/i18';
import {assertNever, getSingleEntryUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import type {FallbackVote, ReportActionResult, ReportDecision} from 'src/declarations/contract/contract.did';
import type {LatestRunValue} from '../storage/latestRunPresentation';
import {fallbackVoteLabel} from '../storage/runLabels';

const secondary = (label: string): LatestRunValue => ({label, className: 'gf-ant-color-secondary'});
const unknown = (): LatestRunValue => ({label: i18.report.unknown, className: 'gf-ant-color-warning'});
const failed = (): LatestRunValue => ({label: i18.home.latestRun.failed, className: 'gf-ant-color-error'});

export function reportActionPresentation(decision: ReportDecision, result: ReportActionResult | undefined, fallbackVote?: FallbackVote): LatestRunValue {
    if (nonNullish(result)) {
        const outcome = getSingleEntryUnion(result.outcome);
        if (!outcome) {
            return unknown();
        }
        switch (outcome.type) {
            case 'Succeeded':
                return {label: fallbackVote ? i18.report.fallbackVoted(fallbackVoteLabel(fallbackVote)) : i18.report.confirmed, className: 'gf-ant-color-success'};
            case 'Failed':
            case 'NotCompleted':
                return failed();
            case 'Unknown':
                return unknown();
            case 'Skipped': {
                const reason = getSingleEntryUnion(outcome.state.reason);
                if (!reason) {
                    return unknown();
                }
                switch (reason.type) {
                    case 'AlreadyVoted':
                        return {label: i18.report.alreadyVoted};
                    case 'PermissionLost':
                        return failed();
                    default:
                        return assertNever(reason);
                }
            }
            default:
                return assertNever(outcome);
        }
    }
    const value = getSingleEntryUnion(decision);
    if (!value) {
        return unknown();
    }
    switch (value.type) {
        case 'NotChecked':
        case 'Required':
        case 'NotApplicable':
            return unknown();
        case 'Unavailable': {
            const reason = getSingleEntryUnion(value.state.reason);
            if (!reason) {
                return unknown();
            }
            switch (reason.type) {
                case 'NoDirectAuthority':
                case 'PermissionLost':
                    return failed();
                case 'MissingProposal':
                case 'InvalidProposal':
                case 'MissingFullRecord':
                case 'InvalidRefreshTimestamp':
                    return unknown();
                default:
                    return assertNever(reason);
            }
        }
        case 'NotRequired': {
            const reason = getSingleEntryUnion(value.state.reason);
            if (!reason) {
                return unknown();
            }
            switch (reason.type) {
                case 'AlreadyVoted':
                    return {label: i18.report.alreadyVoted};
                case 'ZeroVotingPower':
                    return secondary(i18.report.notDueYet);
                case 'DeadlinePassed':
                    return failed();
                case 'OutsideFallbackWindow':
                case 'OutsideRefreshWindow':
                    return secondary(i18.report.notDueYet);
                default:
                    return assertNever(reason);
            }
        }
        default:
            return assertNever(value);
    }
}
