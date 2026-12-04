import {isNullish} from '@dfinity/utils';

export function isEmptyArray<T>(array: Array<T | null | undefined> | null | undefined): array is null | undefined | [] {
    return isNullish(array) || array.length == 0;
}

export const arrayToUint8Array = (bytes: Uint8Array | Array<number>): Uint8Array => {
    return bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
};
