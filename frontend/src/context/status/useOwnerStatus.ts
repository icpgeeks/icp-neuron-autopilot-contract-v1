import {useICCanisterCallContractAnonymous} from 'frontend/src/api/contract/useICCallContract';
import {useEffect, useState} from 'react';
import {getSingleEntryUnion} from '../../utils/core/typescript/typescriptAddons';
import {useAuthContext} from '../auth/AuthProvider';
import {useCanisterContext} from '../canister/CanisterProvider';
import {useStorageContext} from '../storage/StorageProvider';

export const useOwnerStatus = () => {
    const {identity} = useAuthContext();
    const {logger} = useCanisterContext();
    const {call} = useICCanisterCallContractAnonymous('getContractOwner');
    const {state} = useStorageContext();
    const [fallbackOwner, setFallbackOwner] = useState(false);
    useEffect(() => {
        let active = true;
        setFallbackOwner(false);
        if (identity && state.type === 'notAvailable') {
            void call([], {logger, logMessagePrefix: 'getContractOwner'})
                .then((response) => {
                    const result = getSingleEntryUnion(response);
                    if (active && result?.type === 'Ok') {
                        setFallbackOwner(result.state.owner.toText() === identity.getPrincipal().toText());
                    }
                })
                .catch(() => {});
        }
        return () => {
            active = false;
        };
    }, [call, logger, identity, state.type]);
    return (
        !!identity &&
        (state.type === 'available' ? state.data.type === 'Owner' && state.data.state.state.owner.toText() === identity.getPrincipal().toText() : state.type === 'notAvailable' && fallbackOwner)
    );
};
