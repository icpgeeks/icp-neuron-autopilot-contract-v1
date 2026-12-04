import {fromNullable, isNullish, nonNullish} from '@dfinity/utils';
import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {useDynamicTickForTargetTime} from 'frontend/src/hook/useDynamicTickForTargetTime';
import {i18} from 'frontend/src/i18';
import {isTimeReached} from 'frontend/src/utils/core/date/duration';
import {type DataAvailability} from 'frontend/src/utils/core/feature/feature';
import {assertNever, getSingleEntryUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useCallback, useEffect, useMemo, useRef, useState} from 'react';
import type {SetHubUpgradePermissionError} from 'src/declarations/contract/contract.did';
import {reusePromiseWrapper} from '../../utils/core/promise/reusePromise';
import {useCanisterContext} from '../canister/CanisterProvider';
import {useCurrentCanisterIdContext} from '../canisterId/CurrentCanisterIdProvider';
import {usePublicStatusContext} from '../status/PublicStatusProvider';
import {useStorageContext} from '../storage/StorageProvider';

type Outcome = {type: 'success'} | {type: 'error' | 'unknown'; message: string};
type Permission = DataAvailability<{enabled: boolean}, {message: string}>;
type Feedback = {type: 'readError' | 'commandError'; message: string} | {type: 'expired' | 'loading' | 'none'};

// Owned by the session provider: leaving Settings must not cancel the post-command read.
export const useHubUpgradePermission = () => {
    const {logger} = useCanisterContext();
    const {canisterId} = useCurrentCanisterIdContext();
    const {state, fetching: storageFetching, commandInProgress, setCommandInProgress} = useStorageContext();
    const {certificate, status, readFreshControllers} = usePublicStatusContext();
    const {refresh: refreshCertificate} = certificate;
    const {refresh: refreshStatus} = status;
    const {call} = useICCanisterCallContract('setHubUpgradePermission');
    const [outcome, setOutcome] = useState<Outcome>();
    const [sending, setSending] = useState(false);
    const pending = useRef(false);
    const alive = useRef(false);
    useEffect(() => {
        alive.current = true;
        return () => {
            alive.current = false;
        };
    }, []);
    const expiration = certificate.data?.contract_certificate.expiration;
    useDynamicTickForTargetTime(expiration);
    const expired = isTimeReached(expiration);
    const permission = useMemo<Permission>(() => {
        if (certificate.feature.error.isError || status.feature.error.isError) {
            return {type: 'notAvailable', message: i18.common.error.unableTo};
        }
        if (isNullish(certificate.data) || isNullish(status.data) || isNullish(canisterId)) {
            return {type: 'loading'};
        }
        const hub = certificate.data.contract_certificate.hub_canister;
        if (hub.isAnonymous() || hub.toText() === canisterId.toText()) {
            return {type: 'notAvailable', message: i18.common.error.unableTo};
        }
        return {type: 'available', enabled: status.data.settings.controllers.some((controller) => controller.toText() === hub.toText())};
    }, [certificate.data, certificate.feature.error.isError, status.data, status.feature.error.isError, canisterId]);
    const reading = certificate.feature.status.inProgress || status.feature.status.inProgress;
    const feedback = useMemo<Feedback>(() => {
        if (permission.type === 'notAvailable') {
            return {type: 'readError', message: permission.message};
        }
        if (permission.type === 'loading' || (reading && outcome?.type !== 'error' && outcome?.type !== 'unknown')) {
            return {type: 'loading'};
        }
        if (expired) {
            return {type: 'expired'};
        }
        if (outcome?.type === 'error' || outcome?.type === 'unknown') {
            return {type: 'commandError', message: outcome.message};
        }
        return {type: 'none'};
    }, [permission, expired, outcome, reading]);
    const busy = sending || commandInProgress;
    const ownerSnapshot = state.type === 'available' && state.data.type === 'Owner' ? state.data.state : undefined;
    const activeRun = nonNullish(ownerSnapshot) && nonNullish(fromNullable(ownerSnapshot.state.run));
    const disabled = isNullish(ownerSnapshot) || busy || (storageFetching && !activeRun) || reading || expired || permission.type !== 'available' || outcome?.type === 'unknown';
    const retry = useCallback(async () => {
        await Promise.all([refreshCertificate(), refreshStatus()]);
    }, [refreshCertificate, refreshStatus]);
    const setPermission = useMemo(
        () =>
            reusePromiseWrapper(async (enabled: boolean) => {
                if (!alive.current || pending.current || disabled) {
                    return;
                }
                // Render can lag behind the clock, so admission is checked again at click time.
                if (isNullish(expiration) || isTimeReached(expiration)) {
                    setOutcome({type: 'error', message: i18.common.error.unableTo});
                    return;
                }
                pending.current = true;
                setSending(true);
                setCommandInProgress(true);
                setOutcome(undefined);
                try {
                    const response = await call([{enabled}], {logger, logMessagePrefix: 'set_hub_upgrade_permission'});
                    if (!alive.current) {
                        return;
                    }
                    const result: Outcome = 'Ok' in response ? {type: 'success'} : 'Thrown' in response ? {type: 'unknown', message: i18.common.error.unableTo} : permissionError(response.Err);
                    setOutcome(result);
                    if (result.type === 'success' || result.type === 'unknown') {
                        // The status feature owns read errors; they never overwrite the command outcome.
                        try {
                            await readFreshControllers();
                        } catch {
                            /* Render the independent status error. */
                        }
                    }
                    return result;
                } finally {
                    pending.current = false;
                    if (alive.current) {
                        setSending(false);
                        setCommandInProgress(false);
                    }
                }
            }),
        [disabled, expiration, setCommandInProgress, call, logger, readFreshControllers]
    );
    return useMemo(
        () => ({permission, outcome, feedback, expired, disabled, busy, sending, reading, retry, setPermission}),
        [permission, outcome, feedback, expired, disabled, busy, sending, reading, retry, setPermission]
    );
};

function permissionError(value: SetHubUpgradePermissionError): Outcome {
    const error = getSingleEntryUnion(value);
    if (!error) {
        return {type: 'unknown', message: i18.common.error.unableTo};
    }
    switch (error.type) {
        case 'ContractNotActivated':
        case 'PermissionDenied':
        case 'CertificateExpired':
        case 'InvalidHub':
        case 'ContractLocked':
        case 'ManagementCallRejected':
            return {type: 'error', message: i18.common.error.unableTo};
        case 'ManagementEffectUnknown':
            return {type: 'unknown', message: i18.common.error.unableTo};
        default:
            return assertNever(error);
    }
}
