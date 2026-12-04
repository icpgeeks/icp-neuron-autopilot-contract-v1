import {createContext, useContext, type PropsWithChildren} from 'react';
import {useLoggerEvents} from './useLoggerEvents';

const Context = createContext<ReturnType<typeof useLoggerEvents> | undefined>(undefined);
export const LoggerEventsProvider = ({children}: PropsWithChildren) => {
    const value = useLoggerEvents();
    return <Context.Provider value={value}>{children}</Context.Provider>;
};
export const useLoggerEventsContext = () => {
    const value = useContext(Context);
    if (!value) {
        throw new Error('LoggerEventsProvider is missing');
    }
    return value;
};
