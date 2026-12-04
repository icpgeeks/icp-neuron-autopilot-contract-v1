import {Flex} from 'antd';
import {i18} from 'frontend/src/i18';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {Navigate} from 'react-router-dom';
import {useAuthContext} from '../../../context/auth/AuthProvider';
import {useStorageContext} from '../../../context/storage/StorageProvider';
import {PageLoaderComponent} from '../../widgets/PageLoaderComponent';
import {RequestError} from '../../widgets/alert/RequestError';
import {DangerPanel} from './DangerPanel';
import {FallbackVotePanel} from './FallbackVotePanel';

export const SettingsEntryPoint = () => {
    const {identity} = useAuthContext();
    const {state, refresh, fetching, error} = useStorageContext();
    if (!identity) {
        return <Navigate to="/" replace />;
    }
    switch (state.type) {
        case 'loading':
            return <PageLoaderComponent />;
        case 'notAvailable':
            return <RequestError message={i18.common.error.unableTo} retry={refresh} loading={fetching} />;
        case 'available': {
            switch (state.data.type) {
                case 'NotActivated':
                case 'NotOwner':
                    return <Navigate to="/" replace />;
                case 'Owner':
                    return (
                        <Flex vertical gap={16}>
                            <FallbackVotePanel storage={state.data.state.state} refresh={refresh} fetching={fetching} error={error} />
                            <DangerPanel />
                        </Flex>
                    );
                default:
                    return assertNever(state.data);
            }
        }
        default:
            return assertNever(state);
    }
};
