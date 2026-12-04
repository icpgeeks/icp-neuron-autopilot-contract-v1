import {useEffect} from 'react';
import {useCurrentCanisterIdContext} from './CurrentCanisterIdProvider';

export const CurrentCanisterIdPreloader = () => {
    const {fetchCurrentCanisterId} = useCurrentCanisterIdContext();
    useEffect(() => {
        void fetchCurrentCanisterId();
    }, [fetchCurrentCanisterId]);
    return null;
};
