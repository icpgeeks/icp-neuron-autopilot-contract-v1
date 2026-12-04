const NANOS_PER_MILLI = 1_000_000;

export const MILLIS_PER_SECOND: number = 1_000;
export const MILLIS_PER_MINUTE: number = 60 * MILLIS_PER_SECOND;

export const nanosToMillis = (nanos: bigint): bigint => {
    return nanos / BigInt(NANOS_PER_MILLI);
};
