import {ICPToken} from '@dfinity/utils';
import {formatDecimalString, roundDecimalString, type FormatOptions} from '../decimal/decimal';
import {formatNumberParts} from '../format';

/**
 * Formats a token value (BigInt) to human-readable string using decimal precision.
 */
const formatAtomicAmount = (value: bigint | undefined | null, atomicPlaces: number, options?: FormatOptions): string | undefined => {
    if (value == undefined || typeof value != 'bigint') {
        return undefined;
    }
    const isNegative = value < 0n;
    const abs = isNegative ? -value : value;
    const str = abs.toString().padStart(atomicPlaces + 1, '0');
    const intPart = str.slice(0, -atomicPlaces) || '0';
    const fracPart = str.slice(-atomicPlaces);
    return formatNumberParts(intPart, fracPart, isNegative, options);
};

export const formatAtomicAmountRounded = (value: bigint | undefined, atomicPlaces: number = ICPToken.decimals, options?: Omit<FormatOptions, 'thousandSeparator'>): string | undefined => {
    const {maxDecimalPlaces, minDecimalPlaces} = options ?? {};
    const rawFormatted = formatAtomicAmount(value, atomicPlaces);
    const rounded = roundDecimalString(rawFormatted, maxDecimalPlaces ?? atomicPlaces);
    return formatDecimalString(rounded, {thousandSeparator: ' ', maxDecimalPlaces, minDecimalPlaces});
};
