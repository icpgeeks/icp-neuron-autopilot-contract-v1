import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {LATEST_RUN_COUNT} from 'frontend/src/constants';
import {useCallback, useEffect, useMemo} from 'react';
import {useCanisterContext} from '../canister/CanisterProvider';
import {reportError} from './reportResponse';

export const useLatestRuns = () => {
    const {logger} = useCanisterContext();
    const {call, feature, data, invalidate} = useICCanisterCallContract('getRunHistory');
    const refresh = useCallback(async () => {
        await call([{start: 0n, count: LATEST_RUN_COUNT, filter: {All: null}}], {
            logger,
            logMessagePrefix: 'getRunHistory: Latest Runs',
            resetErrorOnBeforeRequest: false,
            onResponseErrorBeforeExit: async (error) => {
                throw new Error(reportError(error));
            }
        });
    }, [call, logger]);
    useEffect(() => {
        void refresh();
        return invalidate;
    }, [refresh, invalidate]);
    return useMemo(() => ({feature, runs: data?.runs, refresh}), [feature, data, refresh]);
};
