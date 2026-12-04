import type {IcManagementDid} from '@icp-sdk/canisters/ic-management';
import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {useCurrentCanisterIdContext} from 'frontend/src/context/canisterId/CurrentCanisterIdProvider';
import {toError} from 'frontend/src/utils/core/error/toError';
import {getDataAvailability, useFeature} from 'frontend/src/utils/core/feature/feature';
import {reusePromiseWrapper} from 'frontend/src/utils/core/promise/reusePromise';
import {safeCall} from 'frontend/src/utils/ic/api/safeCall';
import {useCallback, useMemo, useRef, useState} from 'react';

export const useSystemLogs = () => {
    const {getManagementCanister, logger} = useCanisterContext();
    const {getCanisterId} = useCurrentCanisterIdContext();
    const [records, setRecords] = useState<Array<IcManagementDid.canister_log_record>>();
    const [feature, updateFeature] = useFeature();
    const generation = useRef(0);
    const invalidate = useCallback(() => {
        ++generation.current;
    }, []);
    const refresh = useMemo(
        () =>
            reusePromiseWrapper(async () => {
                const request = ++generation.current;
                updateFeature({status: {inProgress: true}});
                try {
                    const canisterId = await getCanisterId();
                    const managementCanister = await getManagementCanister();
                    if (request !== generation.current || !logger.isEnabled()) {
                        return;
                    }
                    const result = await safeCall(managementCanister.fetchCanisterLogs, {logger, logMessagePrefix: 'fetchCanisterLogs'})(canisterId);
                    if ('Thrown' in result) {
                        throw result.Thrown;
                    }
                    if (request !== generation.current || !logger.isEnabled()) {
                        return;
                    }
                    setRecords([...result.Ok.canister_log_records].reverse());
                    updateFeature({status: {inProgress: false, loaded: true}, error: {isError: false, error: undefined}});
                } catch (cause) {
                    if (request === generation.current && logger.isEnabled()) {
                        updateFeature({status: {inProgress: false, loaded: true}, error: {isError: true, error: toError(cause)}});
                    }
                }
            }),
        [getManagementCanister, getCanisterId, logger, updateFeature]
    );
    const state = useMemo(() => getDataAvailability(records, feature), [records, feature]);
    const getRecordsForExport = useCallback(
        () => (state.type === 'available' && !feature.status.inProgress && logger.isEnabled() ? state.data : undefined),
        [state, feature.status.inProgress, logger]
    );
    return useMemo(
        () => ({state, feature, refresh, invalidate, getRecordsForExport, fetching: feature.status.inProgress, error: feature.error.error}),
        [state, feature, refresh, invalidate, getRecordsForExport]
    );
};
