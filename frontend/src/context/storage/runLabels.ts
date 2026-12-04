import {i18} from 'frontend/src/i18';
import {assertNever, getSingleEntryUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import type {FallbackVote, RunOrigin} from 'src/declarations/contract/contract.did';

export function runOriginLabel(value: RunOrigin): string {
    const variant = getSingleEntryUnion(value);
    if (!variant) {
        return i18.common.unavailable;
    }
    switch (variant.type) {
        case 'Manual':
            return i18.run.manual;
        case 'Timer':
            return i18.run.scheduled;
        default:
            return assertNever(variant);
    }
}

export function fallbackVoteLabel(value: FallbackVote): string {
    const variant = getSingleEntryUnion(value);
    if (!variant) {
        return i18.common.unavailable;
    }
    switch (variant.type) {
        case 'Yes':
            return i18.common.yes;
        case 'No':
            return i18.common.no;
        default:
            return assertNever(variant);
    }
}
