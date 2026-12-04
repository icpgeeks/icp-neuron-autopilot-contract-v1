import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {useCurrentCanisterIdContext} from 'frontend/src/context/canisterId/CurrentCanisterIdProvider';
import {useStorageContext} from 'frontend/src/context/storage/StorageProvider';
import type {PropsWithChildren, ReactNode} from 'react';
import {ErrorBoundaryComponent} from '../../widgets/ErrorBoundaryComponent';
import {ContractDetailsLoadingPanel} from '../common/stub/ContractDetailsLoadingPanel';
import {CurrentCanisterIdLoadingErrorPanel} from '../common/stub/CurrentCanisterIdLoadingErrorPanel';
import {HomeLoadError} from '../home/HomeLoadError';

export const RouteContentWrapper = ({children, childComponentName, requireStorageInformation = true}: PropsWithChildren<{childComponentName: string; requireStorageInformation?: boolean}>) => {
    const {canisterId, feature} = useCurrentCanisterIdContext();
    const {rootLogger} = useCanisterContext();
    const storage = useStorageContext();
    let content: ReactNode;
    if (!feature.status.loaded) {
        content = <ContractDetailsLoadingPanel />;
    } else if (feature.error.isError || !canisterId) {
        content = <CurrentCanisterIdLoadingErrorPanel />;
    } else if (requireStorageInformation && storage.state.type === 'loading') {
        content = <ContractDetailsLoadingPanel />;
    } else if (requireStorageInformation && storage.state.type === 'notAvailable') {
        content = <HomeLoadError retry={storage.retry} loading={storage.fetching} />;
    } else {
        content = children;
    }
    return (
        <ErrorBoundaryComponent childComponentName={childComponentName} logger={rootLogger}>
            {content}
        </ErrorBoundaryComponent>
    );
};
