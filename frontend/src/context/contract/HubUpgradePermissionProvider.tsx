import {createContext, useContext, type PropsWithChildren} from 'react';
import {useHubUpgradePermission} from './useHubUpgradePermission';

const Context = createContext<ReturnType<typeof useHubUpgradePermission> | undefined>(undefined);
export const HubUpgradePermissionProvider = ({children}: PropsWithChildren) => {
    const value = useHubUpgradePermission();
    return <Context.Provider value={value}>{children}</Context.Provider>;
};
export const useHubUpgradePermissionContext = () => {
    const value = useContext(Context);
    if (!value) {
        throw new Error('HubUpgradePermissionProvider is missing');
    }
    return value;
};
