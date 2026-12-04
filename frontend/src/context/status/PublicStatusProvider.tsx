import {createContext, useContext, type PropsWithChildren} from 'react';
import {usePublicStatus} from './usePublicStatus';

const Context = createContext<ReturnType<typeof usePublicStatus> | undefined>(undefined);
export const PublicStatusProvider = ({children}: PropsWithChildren) => {
    const value = usePublicStatus();
    return <Context.Provider value={value}>{children}</Context.Provider>;
};
export const usePublicStatusContext = () => {
    const value = useContext(Context);
    if (!value) {
        throw new Error('PublicStatusProvider is missing');
    }
    return value;
};
