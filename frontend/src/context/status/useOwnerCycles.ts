import {useAuthContext} from '../auth/AuthProvider';
import {useStorageContext} from '../storage/StorageProvider';

export const useOwnerCycles = () => {
    const {identity} = useAuthContext();
    const {state} = useStorageContext();
    if (!identity || state.type !== 'available' || state.data.type !== 'Owner' || state.data.state.state.owner.toText() !== identity.getPrincipal().toText()) {
        return undefined;
    }
    return state.data.state.canister_cycles_state;
};
