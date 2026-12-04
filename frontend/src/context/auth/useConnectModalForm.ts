import {useCallback, useRef, useState} from 'react';
import {useAuthContext} from './AuthProvider';

export const useConnectModalForm = () => {
    const {identity, busy, login} = useAuthContext();
    const [agreements, setAgreements] = useState({validation: false, faq: false, termsOfUse: false, risks: false});
    const pending = useRef(false);
    const canConnect = !identity && !busy && Object.values(agreements).every(Boolean);
    const setAgreement = useCallback(
        (key: keyof typeof agreements, checked: boolean) => {
            if (!busy) {
                setAgreements((previous) => ({...previous, [key]: checked}));
            }
        },
        [busy]
    );
    const connect = useCallback(async () => {
        if (!canConnect || pending.current) {
            return;
        }
        pending.current = true;
        try {
            await login();
        } finally {
            pending.current = false;
        }
    }, [canConnect, login]);
    return {agreements, setAgreement, canConnect, busy, connect};
};
