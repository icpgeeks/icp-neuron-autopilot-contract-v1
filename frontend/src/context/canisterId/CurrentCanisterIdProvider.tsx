import {createContext, useContext, type PropsWithChildren} from 'react';
import {useContractCanisterId} from './useContractCanisterId';

type Context = ReturnType<typeof useContractCanisterId>;
const Context = createContext<Context | undefined>(undefined);
export const useCurrentCanisterIdContext = () => {
    const context = useContext(Context);
    if (!context) {
        throw new Error('CurrentCanisterIdProvider is missing');
    }
    return context;
};
export const CurrentCanisterIdProvider = ({children}: PropsWithChildren) => {
    const value = useContractCanisterId();
    return <Context.Provider value={value}>{children}</Context.Provider>;
};
