import {createContext, useCallback, useContext, useEffect, useMemo, useState, type PropsWithChildren} from 'react';
import {ConnectModal} from '../../components/pages/auth/ConnectModal';
import {useAuthContext} from './AuthProvider';

type Context = {openConnectModal: () => void};
const ConnectModalContext = createContext<Context | undefined>(undefined);

export const useConnectModal = () => {
    const context = useContext(ConnectModalContext);
    if (!context) {
        throw new Error('ConnectModalProvider is missing');
    }
    return context;
};

export const ConnectModalProvider = ({children}: PropsWithChildren) => {
    const {ready, identity, busy} = useAuthContext();
    const [open, setOpen] = useState(false);
    const openConnectModal = useCallback(() => {
        if (ready && !identity && !busy) {
            setOpen(true);
        }
    }, [ready, identity, busy]);
    const closeConnectModal = useCallback(() => {
        if (!busy) {
            setOpen(false);
        }
    }, [busy]);
    useEffect(() => {
        if (identity) {
            setOpen(false);
        }
    }, [identity]);
    const value = useMemo(() => ({openConnectModal}), [openConnectModal]);
    return (
        <ConnectModalContext.Provider value={value}>
            {children}
            {open && !identity ? <ConnectModal onClose={closeConnectModal} /> : null}
        </ConnectModalContext.Provider>
    );
};
