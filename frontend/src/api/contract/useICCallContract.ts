import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {useICCallTypedFor, type OnlyAsyncMethodNames} from 'frontend/src/utils/ic/api/useICCallTypedFor';
import type {ContractAnonymousCanister, ContractCanister} from './ContractCanister';

export const useICCanisterCallContract = <K extends OnlyAsyncMethodNames<ContractCanister>>(method: K) => {
    const {getContractCanister} = useCanisterContext();
    return useICCallTypedFor(getContractCanister, method);
};
export const useICCanisterCallContractAnonymous = <K extends OnlyAsyncMethodNames<ContractAnonymousCanister>>(method: K) => {
    const {getContractAnonymousCanister} = useCanisterContext();
    return useICCallTypedFor(getContractAnonymousCanister, method);
};
