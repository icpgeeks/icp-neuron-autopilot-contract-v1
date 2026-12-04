import {Principal} from '@icp-sdk/core/principal';
import {trimIfDefined} from '../core/string/string';

const getPrincipalIfValid = (value: unknown): Principal | undefined => {
    const text = trimIfDefined(value);
    if (text === undefined) {
        return undefined;
    }
    try {
        return Principal.fromText(text);
    } catch {
        return undefined;
    }
};

export const getCanisterPrincipalIfValid = (value: unknown): Principal | undefined => {
    const principal = getPrincipalIfValid(value);
    if (!principal) {
        return undefined;
    }
    const bytes = principal.toUint8Array();
    return bytes[bytes.length - 1] === 1 ? principal : undefined;
};
