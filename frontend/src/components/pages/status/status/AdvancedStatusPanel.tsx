import {Flex} from 'antd';
import {useEffect} from 'react';
import {useOwnerStatus} from '../../../../context/status/useOwnerStatus';
import {useStorageContext} from '../../../../context/storage/StorageProvider';
import {CanisterStatusPanel} from '../canisterStatus/CanisterStatusPanel';
import {CertificatePanel} from '../certificate/CertificatePanel';
import {ContractEventsPanel} from '../events/ContractEventsPanel';
import {LoggerEventsPanel} from '../loggerEvents/LoggerEventsPanel';
import {SystemLogsPanel} from '../systemLogs/SystemLogsPanel';

export const AdvancedStatusPanel = () => {
    const owner = useOwnerStatus();
    const {refresh} = useStorageContext();
    useEffect(() => {
        void refresh();
    }, [refresh]);
    return (
        <Flex vertical gap={16}>
            {owner ? <ContractEventsPanel /> : null}
            <CertificatePanel />
            <CanisterStatusPanel />
            {owner ? (
                <>
                    <LoggerEventsPanel />
                    <SystemLogsPanel />
                </>
            ) : null}
        </Flex>
    );
};
