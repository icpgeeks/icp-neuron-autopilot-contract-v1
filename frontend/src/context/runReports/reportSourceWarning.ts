import {nonNullish} from '@dfinity/utils';
import {i18} from 'frontend/src/i18';
import {assertNever, getSingleEntryUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import type {DataLoadState, RunReportSummary} from 'src/declarations/contract/contract.did';

export function reportSourceWarning(value: DataLoadState, source: 'neurons' | 'proposals'): string | undefined {
    const state = getSingleEntryUnion(value);
    if (!state) {
        return i18.common.unavailable;
    }
    switch (state.type) {
        case 'Complete':
            return undefined;
        case 'Incomplete':
        case 'Loading':
            return source === 'neurons' ? i18.report.incompleteNeurons : i18.report.incompleteProposals;
        case 'NotStarted':
            return source === 'neurons' ? i18.report.neuronLoadingNotStarted : i18.report.proposalLoadingNotStarted;
        default:
            return assertNever(state);
    }
}

export function reportFollowingWarning(report: RunReportSummary): string | undefined {
    const sourceWarning = reportSourceWarning(report.run.load_results.neurons.state, 'neurons');
    const rulesWarning = followingRulesWarning(report);
    const warnings = [sourceWarning, rulesWarning].filter(nonNullish);
    return warnings.length > 0 ? warnings.join(' ') : undefined;
}

function followingRulesWarning(report: RunReportSummary): string | undefined {
    const source = report.run.load_results.neurons.state;
    if (report.run.connected_count === 0n) {
        return undefined;
    }
    const rules = getSingleEntryUnion(report.voting_power_rules);
    if (!rules) {
        return undefined;
    }
    switch (rules.type) {
        case 'Loaded':
        case 'NotRequired':
            return undefined;
        case 'Unavailable':
            return i18.report.followingRulesUnavailable;
        case 'NotLoaded':
            return 'NotStarted' in source ? undefined : i18.report.followingRulesNotLoaded;
        default:
            return assertNever(rules);
    }
}
