import type {FallbackVote, ReportDecision} from 'src/declarations/contract/contract.did';
import {describe, expect, it} from 'vitest';
import {reportActionPresentation} from './reportActionPresentation';

const required: ReportDecision = {Required: {request_id: 7n, time: 1n}};

describe('reportActionPresentation', () => {
    it('shows Unknown when an action was required but has no result', () => {
        expect(reportActionPresentation(required, undefined)).toEqual({label: 'Unknown', className: 'gf-ant-color-warning'});
    });

    it.each<[FallbackVote, string]>([
        [{Yes: null}, 'Yes'],
        [{No: null}, 'No']
    ])('shows the actual direction %s after a successful fallback vote', (vote, label) => {
        const result = {request_id: 7n, outcome: {Succeeded: null}};
        expect(reportActionPresentation(required, result, vote)).toEqual({label: 'Fallback: voted ' + label, className: 'gf-ant-color-success'});
    });

    it('shows an already recorded vote separately from a successful fallback vote', () => {
        const result = {request_id: 7n, outcome: {Skipped: {reason: {AlreadyVoted: null}}}};
        expect(reportActionPresentation(required, result, {No: null})).toEqual({label: 'Already voted'});
    });
});
