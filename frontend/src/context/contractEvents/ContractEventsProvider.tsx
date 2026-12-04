import {createContext, useContext, type PropsWithChildren} from 'react';
import {useContractEvents} from './useContractEvents';

const Context = createContext<ReturnType<typeof useContractEvents> | undefined>(undefined);
export const ContractEventsProvider = ({children}: PropsWithChildren) => {
    const value = useContractEvents();
    return <Context.Provider value={value}>{children}</Context.Provider>;
};
export const useContractEventsContext = () => {
    const value = useContext(Context);
    if (!value) {
        throw new Error('ContractEventsProvider is missing');
    }
    return value;
};
