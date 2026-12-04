import {fromNullable, nonNullish} from '@dfinity/utils';
import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {i18} from 'frontend/src/i18';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useCallback, useEffect, useMemo, useRef, useState} from 'react';
import type {RunOrigin, StartRunError} from 'src/declarations/contract/contract.did';
import {reusePromiseWrapper} from '../../utils/core/promise/reusePromise';
import {getSingleEntryUnion} from '../../utils/core/typescript/typescriptAddons';
import {useCanisterContext} from '../canister/CanisterProvider';
import type {useStorage} from './useStorage';

type StartRunStorage = Pick<ReturnType<typeof useStorage>, 'state' | 'ownerSnapshot' | 'refreshAfterCommand' | 'applyStorageInformation' | 'commandInProgress' | 'setCommandInProgress'>;

type Attempt = {after: bigint | undefined};

const isNewManual = (run: {id: bigint; origin: RunOrigin} | undefined, attempt: Attempt): boolean =>
    run !== undefined && 'Manual' in run.origin && (attempt.after === undefined || run.id > attempt.after);

export const useStartRunCommand = (storage: StartRunStorage) => {
    const {logger} = useCanisterContext();
    const {state, ownerSnapshot, refreshAfterCommand, applyStorageInformation, commandInProgress, setCommandInProgress} = storage;
    const pending = useRef(false);
    const [failedAttempt, setFailedAttempt] = useState<Attempt>();
    const {call, feature, responseError, setResponseError, updateFeature} = useICCanisterCallContract('startRun');
    const clearError = useCallback(() => {
        setFailedAttempt(undefined);
        setResponseError(undefined);
        updateFeature({error: {isError: false, error: undefined}});
    }, [setResponseError, updateFeature]);
    const startRun = useMemo(
        () =>
            reusePromiseWrapper(async () => {
                if (pending.current || commandInProgress || state.type !== 'available' || state.data.type !== 'Owner') {
                    return;
                }
                const run = fromNullable(state.data.state.state.run);
                if (nonNullish(run)) {
                    return;
                }
                pending.current = true;
                setCommandInProgress(true);
                setFailedAttempt(undefined);
                try {
                    const response = await call([], {
                        logger,
                        logMessagePrefix: 'start_run',
                        onResponseOkBeforeExit: async (response) => {
                            applyStorageInformation(response.storage_information);
                        },
                        onResponseErrorBeforeExit: refreshAfterCommand,
                        // The command may already have succeeded; only re-read the snapshot.
                        onThrownErrorBeforeExit: refreshAfterCommand
                    });
                    if ('Thrown' in response || ('Err' in response && 'AlreadyRunning' in response.Err)) {
                        setFailedAttempt({after: fromNullable(state.data.state.state.last_run)?.id});
                    }
                } finally {
                    pending.current = false;
                    setCommandInProgress(false);
                }
            }),
        [applyStorageInformation, call, commandInProgress, logger, refreshAfterCommand, setCommandInProgress, state]
    );
    const observed = ownerSnapshot?.state;
    const confirmed = failedAttempt !== undefined && observed !== undefined && (isNewManual(fromNullable(observed.run), failedAttempt) || isNewManual(fromNullable(observed.last_run), failedAttempt));
    useEffect(() => {
        if (confirmed) {
            clearError();
        }
    }, [confirmed, clearError]);
    const error = confirmed ? undefined : (feature.error.error?.message ?? (responseError ? errorMessage(responseError) : undefined));
    return useMemo(
        () => ({startRun, busy: commandInProgress || feature.status.inProgress, sending: feature.status.inProgress, error, clearError}),
        [startRun, commandInProgress, feature.status.inProgress, error, clearError]
    );
};

function errorMessage(value: StartRunError): string {
    const error = getSingleEntryUnion(value);
    if (!error) {
        return i18.common.runCouldNotBeStarted;
    }
    switch (error.type) {
        case 'NotActivated':
            return i18.common.error.notActivated;
        case 'NotOwner':
            return i18.common.onlyTheContractOwnerCanStartARun;
        case 'AlreadyRunning':
            return i18.common.aRunIsAlreadyInProgress;
        default:
            return assertNever(error);
    }
}
