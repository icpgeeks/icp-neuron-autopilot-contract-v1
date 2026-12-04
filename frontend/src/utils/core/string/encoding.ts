import {arrayToUint8Array} from '../array/array';

export const decodeUtf8 = (value: Uint8Array | Array<number>): string => new TextDecoder().decode(arrayToUint8Array(value));
