import {toSafeInteger} from '../number/transform';
import {MILLIS_PER_SECOND} from './constants';

const MAX_DATE_MILLIS = 8_640_000_000_000_000;

export const toDateMillis = (value: bigint | number | undefined): number | undefined => {
    const millis = toSafeInteger(value);
    return millis !== undefined && millis >= 0 && millis <= MAX_DATE_MILLIS ? millis : undefined;
};

export function secondsToMillis(value: bigint): bigint;
export function secondsToMillis(value: number): number;
export function secondsToMillis(value: bigint | number): bigint | number;
export function secondsToMillis(value: bigint | number): bigint | number {
    return typeof value === 'bigint' ? value * BigInt(MILLIS_PER_SECOND) : value * MILLIS_PER_SECOND;
}
