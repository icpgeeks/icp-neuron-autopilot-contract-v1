import {isNullish} from '@dfinity/utils';
import {addThousandSeparator, applyDecimalPrecision, formatDecimalString, roundDecimalString, type FormatOptions} from './decimal/decimal';
import {convertFractionalAdaptiveSI} from './si/convert';
import type {ValueWithUnit} from './types';

/**
 * Formats integer and fractional parts into a final string with optional separators and precision.
 */
export const formatNumberParts = (intPart: string, fracPart: string, isNegative: boolean, options?: FormatOptions): string => {
    fracPart = applyDecimalPrecision(fracPart, options);
    if (options?.thousandSeparator) {
        intPart = addThousandSeparator(intPart, options.thousandSeparator);
    }
    const full = fracPart ? `${intPart}.${fracPart}` : intPart;
    return isNegative ? `-${full}` : full;
};

const formatNumber = (value: number | bigint | undefined | null, decimalPlaces: number = 2): string | undefined => {
    const rawFormatted = formatDecimalString(value);
    const rounded = roundDecimalString(rawFormatted, decimalPlaces);
    return formatDecimalString(rounded, {thousandSeparator: ' '});
};

export type Options = {
    decimalPlaces?: number;
    unitSpace?: string;
    fallback?: string;
};
export const formatValueWithUnit = (valueWithUnit: ValueWithUnit | undefined, options?: Options): string => {
    return formatNumberWithUnit(valueWithUnit?.value, valueWithUnit?.unit, options);
};

const formatNumberWithUnit = (value: number | bigint | undefined, unit: string = '', options?: Options): string => {
    const {decimalPlaces = 2, fallback = '-', unitSpace = ''} = options || {};
    if (isNullish(value)) {
        return fallback;
    }
    if (value === 0 || value === 0n) {
        return '0';
    }
    const formatted = formatNumber(value, decimalPlaces);
    if (isNullish(formatted)) {
        return fallback;
    }
    return `${formatted}${unitSpace}${unit}`.trim();
};

export function formatInteger(value: bigint | number): string;
export function formatInteger(value: bigint | number | undefined): string | undefined;
export function formatInteger(value: bigint | number | undefined): string | undefined {
    return value?.toString();
}

export const formatAdaptiveNumber = (value: bigint): string => formatValueWithUnit(convertFractionalAdaptiveSI(value));
