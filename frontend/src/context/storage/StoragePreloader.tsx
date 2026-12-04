import {useEffect} from 'react';
import {useStorageContext} from './StorageProvider';

export const StoragePreloader = () => {
    const {refresh, invalidate} = useStorageContext();
    useEffect(() => {
        void refresh();
        return invalidate;
    }, [refresh, invalidate]);
    return null;
};
