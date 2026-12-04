import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {assertNever, getSingleEntryUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import type {ActionResultSummary, DataLoadProgress, RunOutcome, RunPartOutcome} from 'src/declarations/contract/contract.did';

export type LatestRunValue = {label: string; className?: string};

const unavailable = (): LatestRunValue => ({label: '—', className: 'gf-ant-color-secondary'});
const unknownOutcome = (): LatestRunValue => ({label: i18.report.unknown, className: 'gf-ant-color-warning'});

export function runPartOutcome(value: RunPartOutcome): LatestRunValue {
    const outcome = getSingleEntryUnion(value);
    if (!outcome) {
        return unavailable();
    }
    switch (outcome.type) {
        case 'Success':
            return {label: i18.home.latestRun.completed, className: 'gf-ant-color-success'};
        case 'PartialSuccess':
            return {label: i18.home.latestRun.partiallyCompleted, className: 'gf-ant-color-warning'};
        case 'Failed':
            return {label: i18.home.latestRun.failed, className: 'gf-ant-color-error'};
        default:
            return assertNever(outcome);
    }
}

export function latestRunOutcome(value: RunOutcome): LatestRunValue {
    if (typeof value !== 'object' || value === null || Array.isArray(value) || Object.keys(value).length !== 1) {
        return unknownOutcome();
    }
    const outcome = getSingleEntryUnion(value);
    if (!outcome) {
        return unknownOutcome();
    }
    switch (outcome.type) {
        case 'Success':
            return outcome.state === null ? runPartOutcome({Success: null}) : unknownOutcome();
        case 'PartialSuccess':
            return outcome.state === null ? runPartOutcome({PartialSuccess: null}) : unknownOutcome();
        case 'Failed': {
            const error = outcome.state;
            return typeof error === 'object' && error !== null && typeof error.time === 'bigint' && typeof error.message === 'string' ? runPartOutcome({Failed: null}) : unknownOutcome();
        }
        default:
            return unknownOutcome();
    }
}

export function latestRunLoaded(progress: DataLoadProgress, count: bigint | null = progress.loaded): LatestRunValue {
    const state = getSingleEntryUnion(progress.state);
    if (!state || count === null) {
        return unavailable();
    }
    switch (state.type) {
        case 'NotStarted':
            return runPartOutcome({Failed: null});
        case 'Complete':
            return {label: formatInteger(count)};
        case 'Loading':
        case 'Incomplete':
            return progress.loaded > 0n ? {label: formatInteger(count), className: 'gf-ant-color-warning'} : runPartOutcome({Failed: null});
        default:
            return assertNever(state);
    }
}

export function latestRunActions(summary: ActionResultSummary): LatestRunValue {
    const state = getSingleEntryUnion(summary.state);
    if (!state || state.type !== 'Finished') {
        return unavailable();
    }
    const outcome = getSingleEntryUnion(state.state);
    if (!outcome) {
        return unavailable();
    }
    if (outcome.type === 'Success') {
        const notNeeded =
            summary.no_actions_required && summary.progress.succeeded === 0n && summary.failed === 0n && summary.unknown === 0n && summary.unavailable === 0n && summary.not_completed === 0n;
        return {label: notNeeded ? i18.home.latestRun.notNeeded : formatInteger(summary.progress.succeeded)};
    }
    return outcome.type === 'PartialSuccess' ? {label: formatInteger(summary.progress.succeeded), className: 'gf-ant-color-warning'} : runPartOutcome(state.state);
}
