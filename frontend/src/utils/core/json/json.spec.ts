import {describe, expect, it} from 'vitest';
import {jsonStringifyStrict} from './json';

describe('jsonStringifyStrict', () => {
    it('preserves the exact decimal values of large event IDs and cycle balances', () => {
        const event = {id: 9_007_199_254_740_993n, cycles: 18_446_744_073_709_551_615n};
        expect(JSON.parse(jsonStringifyStrict(event))).toEqual({
            id: {type: 'bigint', value: '9007199254740993'},
            cycles: {type: 'bigint', value: '18446744073709551615'}
        });
    });

    it('rejects a circular event instead of replacing it with a placeholder', () => {
        const event: {self?: unknown} = {};
        event.self = event;
        expect(() => jsonStringifyStrict(event)).toThrow(TypeError);
    });
});
