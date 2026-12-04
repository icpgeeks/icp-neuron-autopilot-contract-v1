import {Flex} from 'antd';
import {i18} from 'frontend/src/i18';
import {useCallback, useEffect} from 'react';
import {usePublicStatusContext} from '../../../../context/status/PublicStatusProvider';
import {useRefreshStatusCycles} from '../../../../context/status/useRefreshStatusCycles';
import {useStorageContext} from '../../../../context/storage/StorageProvider';
import {KeyValueVertical} from '../../../widgets/KeyValueVertical';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelHeader} from '../../../widgets/PanelHeader';
import {ReloadIconButton} from '../../../widgets/button/ReloadIconButton';
import {Cycles} from '../../common/Cycles';
import {CanisterId, CanisterMetadataStatusContent} from '../canisterStatus/CanisterStatusPanel';
import {CertificateExpirationDate} from '../certificate/CertificateExpirationDate';

export const SimpleStatusPanel = () => {
    const {status, cycles, certificate, metadata} = usePublicStatusContext();
    const {refresh: refreshStorage} = useStorageContext();
    const {refresh: refreshStatus} = status;
    const refreshCycles = useRefreshStatusCycles();
    const {refresh: refreshCertificate} = certificate;
    const {refresh: refreshMetadata} = metadata;
    const busy = status.feature.status.inProgress || cycles.feature.status.inProgress || certificate.feature.status.inProgress || metadata.feature.status.inProgress;
    const loaded = status.feature.status.loaded && cycles.feature.status.loaded && certificate.feature.status.loaded && metadata.feature.status.loaded;
    const refresh = useCallback(async () => {
        await Promise.all([refreshStatus(), refreshCycles(), refreshCertificate(), refreshMetadata()]);
    }, [refreshStatus, refreshCycles, refreshCertificate, refreshMetadata]);
    useEffect(() => {
        void refreshStorage();
    }, [refreshStorage]);
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <Flex justify="space-between">
                    <PanelHeader title={i18.status.contractStatus} />
                    <ReloadIconButton aria-label={i18.status.refreshStatus} disabled={busy || !loaded} loading={busy} onClick={() => void refresh()} />
                </Flex>
                <KeyValueVertical label={i18.status.certificateExpirationDate} value={<CertificateExpirationDate />} />
                <Flex vertical gap={16}>
                    <KeyValueVertical label={i18.status.contractCanisterId} value={<CanisterId />} />
                    <KeyValueVertical label={i18.status.cycles} value={<Cycles />} />
                </Flex>
                <CanisterMetadataStatusContent />
            </Flex>
        </PanelCard>
    );
};
