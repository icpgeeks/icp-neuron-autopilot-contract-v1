import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {toError} from 'frontend/src/utils/core/error/toError';
import {getDataAvailability, useFeature} from 'frontend/src/utils/core/feature/feature';
import {getSingleEntryUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {safeCallTyped} from 'frontend/src/utils/ic/api/safeCall';
import {useCallback, useMemo, useRef, useState} from 'react';
import type {StorageInformation} from 'src/declarations/contract/contract.did';

export type StorageAccess = {type: 'Owner'; state: StorageInformation} | {type: 'NotActivated'; state: null} | {type: 'NotOwner'; state: null};

export const useStorage = () => {
    const {logger, getContractCanister} = useCanisterContext();
    const [feature, updateFeature] = useFeature();
    const generation = useRef(0);
    const inFlight = useRef<Promise<void>>();
    const lastAcceptedVersion = useRef<bigint>();
    const invalidate = useCallback(() => {
        ++generation.current;
        inFlight.current = undefined;
    }, []);
    const [access, setAccess] = useState<StorageAccess>();
    const [commandInProgress, setCommandInProgress] = useState(false);
    const [fallbackUnknown, setFallbackUnknown] = useState(false);
    const fallbackUnknownRef = useRef(false);
    const markFallbackUnknown = useCallback(() => {
        fallbackUnknownRef.current = true;
        setFallbackUnknown(true);
    }, []);
    const isFallbackUnknown = useCallback(() => fallbackUnknownRef.current, []);
    const applyStorageInformation = useCallback(
        (snapshot: StorageInformation) => {
            if (lastAcceptedVersion.current !== undefined && snapshot.update_version < lastAcceptedVersion.current) {
                logger.warn('Ignored an older storage response', snapshot.update_version);
                return;
            }
            lastAcceptedVersion.current = snapshot.update_version;
            setAccess({type: 'Owner', state: snapshot});
            // A command snapshot confirms data without finishing an in-flight getter.
            updateFeature({status: {loaded: true}, error: {isError: false, error: undefined}});
        },
        [logger, updateFeature]
    );
    const readStorage = useCallback(
        async (request: number) => {
            updateFeature({status: {inProgress: true}});
            try {
                const actor = await getContractCanister();
                if (request !== generation.current) {
                    return;
                }
                const response = await safeCallTyped(actor.getStorageInformation, {logger, logMessagePrefix: 'getStorageInformation'})();
                if (request !== generation.current) {
                    return;
                }
                if ('Ok' in response) {
                    applyStorageInformation(response.Ok.storage_information);
                } else if ('Err' in response) {
                    const error = getSingleEntryUnion(response.Err);
                    if (!error) {
                        throw new Error('Empty storage error');
                    }
                    setAccess(error);
                    updateFeature({error: {isError: false, error: undefined}});
                } else {
                    updateFeature({error: {isError: true, error: response.Thrown}});
                }
            } catch (cause) {
                if (request === generation.current) {
                    const error = toError(cause);
                    logger.error('getStorageInformation failed', error);
                    updateFeature({error: {isError: true, error}});
                }
            } finally {
                if (request === generation.current) {
                    updateFeature({status: {inProgress: false, loaded: true}});
                }
            }
        },
        [getContractCanister, updateFeature, logger, applyStorageInformation]
    );
    const readFresh = useCallback(() => {
        const request = ++generation.current;
        const reading = readStorage(request).finally(() => {
            if (request === generation.current) {
                inFlight.current = undefined;
            }
        });
        inFlight.current = reading;
        return reading;
    }, [readStorage]);
    const refresh = useCallback(() => inFlight.current ?? readFresh(), [readFresh]);
    const retry = useCallback(() => refresh(), [refresh]);
    const state = useMemo(() => getDataAvailability(access, feature), [access, feature]);
    const ownerSnapshot = access?.type === 'Owner' ? access.state : undefined;
    return useMemo(
        () => ({
            state,
            ownerSnapshot,
            refresh,
            refreshAfterCommand: readFresh,
            retry,
            feature,
            invalidate,
            applyStorageInformation,
            fetching: feature.status.inProgress,
            error: feature.error.error,
            commandInProgress,
            setCommandInProgress,
            fallbackUnknown,
            markFallbackUnknown,
            isFallbackUnknown
        }),
        [state, ownerSnapshot, refresh, readFresh, retry, feature, invalidate, applyStorageInformation, commandInProgress, fallbackUnknown, markFallbackUnknown, isFallbackUnknown]
    );
};
