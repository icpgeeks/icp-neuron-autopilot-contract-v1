import type {Token} from '@dfinity/utils';
import {formatAtomicAmountRounded} from '../number/atomic/atomic';
import type {FormatOptions} from '../number/decimal/decimal';

export const formatTokenAmountWithSymbol = (value: bigint | undefined, token: Token, options?: {fallback?: string} & Omit<FormatOptions, 'thousandSeparator'>): string => {
    const {fallback = '-', maxDecimalPlaces = token.decimals, minDecimalPlaces} = options ?? {};
    const amount = formatAtomicAmountRounded(value, token.decimals, {maxDecimalPlaces, minDecimalPlaces});
    return amount === undefined ? fallback : `${amount} ${token.symbol}`;
};
