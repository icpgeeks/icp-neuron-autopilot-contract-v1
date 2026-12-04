import {AnonymousIdentity, HttpAgent, type Identity} from '@icp-sdk/core/agent';
import {useAuthContext} from 'frontend/src/context/auth/AuthProvider';
import {IS_LOCAL} from 'frontend/src/utils/ic/constants';
import {createContext, useCallback, useContext, useMemo, useRef, type MutableRefObject, type PropsWithChildren} from 'react';

type Context = {getAgent: () => Promise<HttpAgent>; getAnonymousAgent: () => Promise<HttpAgent>};
const Context = createContext<Context | undefined>(undefined);

export const useAgentContext = () => {
    const context = useContext(Context);
    if (!context) {
        throw new Error('AgentProvider is missing');
    }
    return context;
};

export const AgentProvider = ({children}: PropsWithChildren) => {
    const {identity} = useAuthContext();
    const agentRef = useRef<Promise<HttpAgent>>();
    const anonymousAgentRef = useRef<Promise<HttpAgent>>();
    const getAnonymousAgent = useCallback(() => getAgentCommon(anonymousAgentRef, new AnonymousIdentity()), []);
    const getAgent = useCallback(() => (identity ? getAgentCommon(agentRef, identity) : getAnonymousAgent()), [identity, getAnonymousAgent]);
    const value = useMemo(() => ({getAgent, getAnonymousAgent}), [getAgent, getAnonymousAgent]);
    return <Context.Provider value={value}>{children}</Context.Provider>;
};

function getAgentCommon(reference: MutableRefObject<Promise<HttpAgent> | undefined>, identity: Identity): Promise<HttpAgent> {
    if (!reference.current) {
        reference.current = HttpAgent.create({identity, host: window.location.origin, shouldFetchRootKey: IS_LOCAL}).catch((error) => {
            reference.current = undefined;
            throw error;
        });
    }
    return reference.current;
}
