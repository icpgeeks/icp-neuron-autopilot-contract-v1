import type {Principal} from '@icp-sdk/core/principal';
import {apiLogger} from 'frontend/src/context/logger/logger';
import {useSessionLogger} from 'frontend/src/context/logger/useSessionLogger';
import {i18} from 'frontend/src/i18';
import {toError} from 'frontend/src/utils/core/error/toError';
import {useFeature} from 'frontend/src/utils/core/feature/feature';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {reusePromiseWrapper} from 'frontend/src/utils/core/promise/reusePromise';
import {safeCall} from 'frontend/src/utils/ic/api/safeCall';
import {getCanisterPrincipalIfValid} from 'frontend/src/utils/ic/principal';
import {useCallback, useMemo, useRef, useState} from 'react';

export const useContractCanisterId = () => {
    const [canisterId, setCanisterId] = useState<Principal>();
    const logger = useSessionLogger(apiLogger);
    const [feature, updateFeature] = useFeature();
    const principalRef = useRef<Principal>();
    const getCanisterId = useMemo(
        () =>
            reusePromiseWrapper(async () => {
                if (principalRef.current) {
                    return principalRef.current;
                }
                updateFeature({status: {inProgress: true}});
                try {
                    const response = await safeCall(fetch, {logger, logMessagePrefix: 'getCanisterId'})('/get_canister_id');
                    if ('Thrown' in response) {
                        throw response.Thrown;
                    }
                    if (!response.Ok.ok) {
                        throw new Error(i18.status.canisterIdLoadFailed(formatInteger(response.Ok.status)));
                    }
                    const principal = getCanisterPrincipalIfValid(await response.Ok.text());
                    if (!principal) {
                        throw new Error('Invalid canister principal');
                    }
                    principalRef.current = principal;
                    setCanisterId(principal);
                    updateFeature({status: {inProgress: false, loaded: true}, error: {isError: false, error: undefined}});
                    return principal;
                } catch (cause) {
                    const error = toError(cause);
                    logger.error('getCanisterId failed', error);
                    updateFeature({status: {inProgress: false, loaded: true}, error: {isError: true, error}});
                    throw error;
                }
            }),
        [logger, updateFeature]
    );
    const fetchCurrentCanisterId = useCallback(async () => {
        try {
            await getCanisterId();
        } catch {
            /* The feature retains the loading error. */
        }
    }, [getCanisterId]);
    return useMemo(() => ({canisterId, getCanisterId, fetchCurrentCanisterId, feature}), [canisterId, getCanisterId, fetchCurrentCanisterId, feature]);
};
