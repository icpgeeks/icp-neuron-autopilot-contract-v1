import {createContext, useContext, type PropsWithChildren} from 'react';
import {useRunHistory} from './useRunHistory';

const Context = createContext<ReturnType<typeof useRunHistory> | undefined>(undefined);
export const RunHistoryProvider = ({children}: PropsWithChildren) => {
    const value = useRunHistory();
    return <Context.Provider value={value}>{children}</Context.Provider>;
};
export const useRunHistoryContext = () => {
    const value = useContext(Context);
    if (!value) {
        throw new Error('RunHistoryProvider is missing');
    }
    return value;
};
