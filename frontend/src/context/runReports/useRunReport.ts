import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {getDataAvailability} from 'frontend/src/utils/core/feature/feature';
import {reusePromiseWrapper} from 'frontend/src/utils/core/promise/reusePromise';
import {useMemo} from 'react';
import {reportReadError} from './reportResponse';

export const useRunReport = (runId: bigint) => {
    const {logger} = useCanisterContext();
    const {call, data, feature, invalidate} = useICCanisterCallContract('getRunReport');
    const refresh = useMemo(
        () =>
            reusePromiseWrapper(async () => {
                await call([{run_id: runId}], {
                    logger,
                    logMessagePrefix: 'getRunReport',
                    onResponseErrorBeforeExit: async (error) => {
                        throw reportReadError(error);
                    }
                });
            }),
        [call, logger, runId]
    );
    const state = useMemo(() => getDataAvailability(data, feature), [data, feature]);
    return useMemo(() => ({state, feature, refresh, invalidate, fetching: feature.status.inProgress, error: feature.error.error}), [state, feature, refresh, invalidate]);
};
