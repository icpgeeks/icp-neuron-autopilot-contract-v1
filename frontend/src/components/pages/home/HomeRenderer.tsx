import {InfoCircleOutlined} from '@ant-design/icons';
import {fromNullable, nonNullish} from '@dfinity/utils';
import {Flex, Result} from 'antd';
import {i18} from 'frontend/src/i18';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useAuthContext} from '../../../context/auth/AuthProvider';
import {useActivateContract} from '../../../context/contract/useActivateContract';
import {useStorageContext} from '../../../context/storage/StorageProvider';
import {PanelCard} from '../../widgets/PanelCard';
import {PanelHeader} from '../../widgets/PanelHeader';
import {LoginButton} from '../auth/LoginButton';
import {ContractDetailsLoadingPanel} from '../common/stub/ContractDetailsLoadingPanel';
import {ActivationPanel} from './ActivationPanel';
import {HomeLoadError} from './HomeLoadError';
import {HomePanels} from './HomePanels';
import {RunRenderer} from './run/RunRenderer';

export const HomeRenderer = () => {
    const {identity} = useAuthContext();
    const {state, refresh, retry, fetching} = useStorageContext();
    const activation = useActivateContract();
    if (!identity) {
        return <AnonymousHome />;
    }
    switch (state.type) {
        case 'loading':
            return <ContractDetailsLoadingPanel />;
        case 'notAvailable':
            return <HomeLoadError retry={retry} loading={fetching} />;
        case 'available': {
            switch (state.data.type) {
                case 'NotActivated':
                    return <ActivationPanel activation={activation} />;
                case 'NotOwner':
                    return (
                        <PanelCard>
                            <Result icon={<InfoCircleOutlined />} title={i18.home.privateContract} />
                        </PanelCard>
                    );
                case 'Owner': {
                    const storage = state.data.state.state;
                    const run = fromNullable(storage.run);
                    const lastRun = fromNullable(storage.last_run);
                    if (nonNullish(run)) {
                        return <RunRenderer run={run} fetching={fetching} refresh={refresh} />;
                    }
                    return <HomePanels nextRunTime={storage.schedule.next_run_time} lastRun={lastRun} connectedCount={storage.connected_count} statistics={storage.run_statistics} />;
                }
                default:
                    return assertNever(state.data);
            }
        }
        default:
            return assertNever(state);
    }
};

const AnonymousHome = () => {
    return (
        <Flex vertical gap={16}>
            <PanelCard>
                <Flex vertical gap={16}>
                    <PanelHeader title={i18.home.keepYourNeuronsVoting} />
                    <div>{i18.home.automationDescription}</div>
                    <div>
                        <LoginButton label={i18.auth.connectConfirmation.connectButton} />
                    </div>
                </Flex>
            </PanelCard>
        </Flex>
    );
};
