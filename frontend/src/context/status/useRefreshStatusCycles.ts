import {useCallback} from 'react';
import {useAuthContext} from '../auth/AuthProvider';
import {useStorageContext} from '../storage/StorageProvider';
import {usePublicStatusContext} from './PublicStatusProvider';

export const useRefreshStatusCycles = () => {
    const {identity} = useAuthContext();
    const {state, refresh: refreshStorage} = useStorageContext();
    const {cycles} = usePublicStatusContext();
    const {refresh: refreshCycles} = cycles;
    const mayReadOwnerSnapshot = !!identity && (state.type !== 'available' || state.data.type === 'Owner');
    return useCallback(async () => {
        await Promise.all([refreshCycles(), mayReadOwnerSnapshot ? refreshStorage() : undefined]);
    }, [mayReadOwnerSnapshot, refreshCycles, refreshStorage]);
};
