import {useDynamicTick} from 'frontend/src/hook/useDynamicTick';
import {toDateMillis} from 'frontend/src/utils/core/date/transform';
import {useMemo} from 'react';

export const useDynamicTickForTargetTime = (expiration: bigint | undefined, offsetMillis?: Array<number>): {targetTimeMillis: number | undefined; tick: number} => {
    const targetTimeMillis = useMemo(() => toDateMillis(expiration), [expiration]);

    const tick = useDynamicTick(targetTimeMillis, offsetMillis);

    return {targetTimeMillis, tick};
};
