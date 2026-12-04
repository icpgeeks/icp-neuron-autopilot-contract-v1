import type {ReportReadError} from 'src/declarations/contract/contract.did';
import {describe, expect, it} from 'vitest';
import {ReportUnavailableError, reportResponse} from './reportResponse';

describe('reportResponse', () => {
    it.each<{error: ReportReadError; message: string}>([
        {error: {NotActivated: null}, message: 'The contract is not activated.'},
        {error: {NotOwner: null}, message: 'Only the owner can read run reports.'},
        {error: {ReportNotFinished: null}, message: 'The report is available after the run finishes.'}
    ])('reports "$message" for the corresponding canister error', ({error, message}) => {
        expect(() => reportResponse({Err: error})).toThrow(new Error(message));
    });

    it('preserves the original error when reading the report fails during transport', async () => {
        const transportError = new TypeError('Network request failed');
        const response = Promise.resolve().then(() => reportResponse({Thrown: transportError}));
        await expect(response).rejects.toBe(transportError);
    });

    it.each(['RunNotFound', 'RunEvicted'] as const)('uses the same message and preserves the %s error kind', async (kind) => {
        const error: ReportReadError = kind === 'RunNotFound' ? {RunNotFound: null} : {RunEvicted: null};
        const response = Promise.resolve().then(() => reportResponse({Err: error}));
        await expect(response).rejects.toBeInstanceOf(ReportUnavailableError);
        await expect(response).rejects.toMatchObject({kind, message: 'Run not found.'});
    });
});
