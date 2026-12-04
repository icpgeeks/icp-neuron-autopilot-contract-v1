import type {ActionResultSummary, RunOutcome} from 'src/declarations/contract/contract.did';
import {describe, expect, it} from 'vitest';
import {latestRunActions, latestRunLoaded, latestRunOutcome} from './latestRunPresentation';

describe('latestRunPresentation', () => {
    describe('latestRunOutcome', () => {
        it.each<{outcome: RunOutcome; label: string; className: string}>([
            {outcome: {Success: null}, label: 'Completed', className: 'gf-ant-color-success'},
            {outcome: {PartialSuccess: null}, label: 'Partially Completed', className: 'gf-ant-color-warning'},
            {outcome: {Failed: {time: 1n, message: 'Processing interrupted'}}, label: 'Failed', className: 'gf-ant-color-error'}
        ])('shows $label for the reported outcome', ({outcome, label, className}) => {
            expect(latestRunOutcome(outcome)).toEqual({label, className});
        });

        it('shows Unknown when a success response carries an invalid payload', () => {
            const invalidOutcome = {Success: {}} as unknown as RunOutcome;
            expect(latestRunOutcome(invalidOutcome)).toEqual({label: 'Unknown', className: 'gf-ant-color-warning'});
        });
    });

    describe('latestRunActions', () => {
        it.each([
            {noActionsRequired: true, notRequired: 0n, label: 'Not Needed'},
            {noActionsRequired: false, notRequired: 2n, label: '0'}
        ])('shows $label when noActionsRequired is $noActionsRequired', ({noActionsRequired, notRequired, label}) => {
            const summary: ActionResultSummary = {
                state: {Finished: {Success: null}},
                progress: {total: notRequired, processed: notRequired, succeeded: 0n},
                not_required: notRequired,
                not_applicable: 0n,
                not_completed: 0n,
                issue: [],
                unknown: 0n,
                no_actions_required: noActionsRequired,
                failed: 0n,
                unavailable: 0n
            };
            expect(latestRunActions(summary)).toEqual({label});
        });
    });

    describe('latestRunLoaded', () => {
        it('shows the records already loaded with a warning when loading is incomplete', () => {
            const progress = {loaded: 4n, state: {Incomplete: {time: 1n, message: 'Read interrupted', truncated: false}}};
            expect(latestRunLoaded(progress)).toEqual({label: '4', className: 'gf-ant-color-warning'});
        });
    });
});
