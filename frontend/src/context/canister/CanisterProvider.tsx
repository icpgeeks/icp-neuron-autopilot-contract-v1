import {IcManagementCanister} from '@icp-sdk/canisters/ic-management';
import type {HttpAgent} from '@icp-sdk/core/agent';
import type {Principal} from '@icp-sdk/core/principal';
import {ContractAnonymousCanister, ContractCanister} from 'frontend/src/api/contract/ContractCanister';
import {useAgentContext} from 'frontend/src/context/agent/AgentProvider';
import {useAuthContext} from 'frontend/src/context/auth/AuthProvider';
import {useCurrentCanisterIdContext} from 'frontend/src/context/canisterId/CurrentCanisterIdProvider';
import {applicationLogger} from 'frontend/src/context/logger/logger';
import {useSessionLogger} from 'frontend/src/context/logger/useSessionLogger';
import {wrapWithTryCatch} from 'frontend/src/utils/core/object/objectProxyUtils';
import {isDelegationExpired} from 'frontend/src/utils/ic/delegationUtils';
import type {Logger} from 'frontend/src/utils/logger/Logger';
import {createContext, useCallback, useContext, useMemo, useRef, type MutableRefObject, type PropsWithChildren} from 'react';

type ContractAccess = {withDelegationHandler: ContractCanister; readEventsForDownload: ContractCanister['getStorageEventsSnapshot']};

type Context = {
    getContractCanister: () => Promise<ContractCanister>;
    getContractEventsDownloadReader: () => Promise<ContractCanister['getStorageEventsSnapshot']>;
    getContractAnonymousCanister: () => Promise<ContractAnonymousCanister>;
    getManagementCanister: () => Promise<IcManagementCanister>;
    logger: Logger;
    rootLogger: Logger;
};
const Context = createContext<Context | undefined>(undefined);
export const useCanisterContext = () => {
    const context = useContext(Context);
    if (!context) {
        throw new Error('CanisterProvider is missing');
    }
    return context;
};

export const CanisterProvider = ({children}: PropsWithChildren) => {
    const {identity, logout} = useAuthContext();
    const {getAgent, getAnonymousAgent} = useAgentContext();
    const {getCanisterId} = useCurrentCanisterIdContext();
    const contractRef = useRef<Promise<ContractAccess>>();
    const anonymousRef = useRef<Promise<ContractAnonymousCanister>>();
    const managementRef = useRef<Promise<IcManagementCanister>>();
    const rootLogger = useSessionLogger(applicationLogger);
    const logger = useMemo(() => rootLogger.createChild('[API]'), [rootLogger]);
    const handleAgentError = useCallback(
        async (error: unknown) => {
            if (logger.isEnabled() && identity && isDelegationExpired(error)) {
                logger.log('Delegation expired; disconnecting', {error});
                await logout();
            }
        },
        [identity, logger, logout]
    );
    const getContractAccess = useCallback(
        () =>
            getCanisterCommon(contractRef, getAgent, getCanisterId, (args) => {
                const actor = ContractCanister.create(args);
                return {
                    withDelegationHandler: wrapWithTryCatch(actor, handleAgentError),
                    // The download classifies query errors before logging a summary. The auth provider still monitors delegation expiry.
                    readEventsForDownload: actor.getStorageEventsSnapshot
                };
            }),
        [getAgent, getCanisterId, handleAgentError]
    );
    const getContractCanister = useCallback(async () => (await getContractAccess()).withDelegationHandler, [getContractAccess]);
    const getContractEventsDownloadReader = useCallback(async () => (await getContractAccess()).readEventsForDownload, [getContractAccess]);
    const getContractAnonymousCanister = useCallback(
        () => getCanisterCommon(anonymousRef, getAnonymousAgent, getCanisterId, (args) => ContractAnonymousCanister.create(args)),
        [getAnonymousAgent, getCanisterId]
    );
    const getManagementCanister = useCallback(() => {
        if (!managementRef.current) {
            managementRef.current = getAgent()
                .then((agent) => wrapWithTryCatch(IcManagementCanister.create({agent}), handleAgentError))
                .catch((error) => {
                    managementRef.current = undefined;
                    throw error;
                });
        }
        return managementRef.current;
    }, [getAgent, handleAgentError]);
    const value = useMemo(
        () => ({getContractCanister, getContractEventsDownloadReader, getContractAnonymousCanister, getManagementCanister, logger, rootLogger}),
        [getContractCanister, getContractEventsDownloadReader, getContractAnonymousCanister, getManagementCanister, logger, rootLogger]
    );
    return <Context.Provider value={value}>{children}</Context.Provider>;
};

function getCanisterCommon<T>(
    reference: MutableRefObject<Promise<T> | undefined>,
    getAgent: () => Promise<HttpAgent>,
    getCanisterId: () => Promise<Principal>,
    create: (args: {agent: HttpAgent; canisterId: Principal}) => T
): Promise<T> {
    if (!reference.current) {
        reference.current = (async () => {
            const canisterId = await getCanisterId();
            const agent = await getAgent();
            return create({agent, canisterId});
        })().catch((error) => {
            reference.current = undefined;
            throw error;
        });
    }
    return reference.current;
}
