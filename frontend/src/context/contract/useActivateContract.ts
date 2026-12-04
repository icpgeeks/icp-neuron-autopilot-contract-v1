import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {useAuthContext} from 'frontend/src/context/auth/AuthProvider';
import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {useStorageContext} from 'frontend/src/context/storage/StorageProvider';
import {i18} from 'frontend/src/i18';
import {reusePromiseWrapper} from 'frontend/src/utils/core/promise/reusePromise';
import {trimIfDefined} from 'frontend/src/utils/core/string/string';
import {assertNever, getSingleEntryUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useMemo, useRef} from 'react';
import type {ActivateContractError} from 'src/declarations/contract/contract.did';

export const useActivateContract = () => {
    const {identity} = useAuthContext();
    const {logger} = useCanisterContext();
    const {call, feature, responseError} = useICCanisterCallContract('activateContract');
    const {refreshAfterCommand, commandInProgress, setCommandInProgress, activationCodeInput: code, setActivationCodeInput: setCode} = useStorageContext();
    const pending = useRef(false);
    const activationCode = trimIfDefined(code);
    const activate = useMemo(
        () =>
            reusePromiseWrapper(async () => {
                if (!identity || activationCode === undefined || pending.current || commandInProgress) {
                    return;
                }
                pending.current = true;
                setCommandInProgress(true);
                try {
                    // The activation code is never passed to the browser logger.
                    await call(
                        [
                            {
                                contract_owner: identity.getPrincipal(),
                                check_permission_strategy: {CheckContractActivationCode: {code: activationCode}}
                            }
                        ],
                        {
                            logger,
                            logMessagePrefix: 'activateContract',
                            argsToLog: [{contract_owner: identity.getPrincipal()}]
                        }
                    );
                } finally {
                    // Refresh shared access even when the activation form has unmounted.
                    await refreshAfterCommand();
                    setCommandInProgress(false);
                    pending.current = false;
                }
            }),
        [identity, activationCode, commandInProgress, call, logger, refreshAfterCommand, setCommandInProgress]
    );
    const error = feature.error.isError ? i18.common.error.unableTo : responseError ? activationErrorMessage(responseError) : undefined;
    const canActivate = identity !== undefined && activationCode !== undefined && !commandInProgress && !feature.status.inProgress;
    return useMemo(
        () => ({code, setCode, canActivate, busy: commandInProgress || feature.status.inProgress, error, activate}),
        [code, setCode, canActivate, commandInProgress, feature.status.inProgress, error, activate]
    );
};

function activationErrorMessage(value: ActivateContractError): string {
    const error = getSingleEntryUnion(value);
    if (!error) {
        return i18.common.error.unableTo;
    }
    switch (error.type) {
        case 'ValidationFailed':
            return i18.auth.incorrectActivationCode;
        case 'ContractLocked':
        case 'AlreadyActivated':
        case 'ContractActivationNotRequired':
        case 'ContractCallError':
            return i18.common.error.unableTo;
        default:
            return assertNever(error);
    }
}
