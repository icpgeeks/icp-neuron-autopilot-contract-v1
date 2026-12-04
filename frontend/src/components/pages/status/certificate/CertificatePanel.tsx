import {Flex} from 'antd';
import {i18} from 'frontend/src/i18';
import {usePublicStatusContext} from '../../../../context/status/PublicStatusProvider';
import {KeyValueVertical} from '../../../widgets/KeyValueVertical';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelHeader} from '../../../widgets/PanelHeader';
import {RemoteValue} from '../../../widgets/RemoteValue';
import {ReloadIconButton} from '../../../widgets/button/ReloadIconButton';
import {CopyableUIDComponent} from '../../../widgets/uid/CopyableUIDComponent';
import {CertificateExpirationDate} from './CertificateExpirationDate';

export const CertificatePanel = () => {
    const {certificate} = usePublicStatusContext();
    const {inProgress, loaded} = certificate.feature.status;
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <Flex justify="space-between">
                    <PanelHeader title={i18.status.contractCertificate} />
                    <ReloadIconButton aria-label={i18.status.refreshCertificate} disabled={inProgress || !loaded} loading={inProgress} onClick={() => void certificate.refresh()} />
                </Flex>
                <Flex vertical gap={8}>
                    <KeyValueVertical label={i18.status.certificateExpirationDate} value={<CertificateExpirationDate />} />
                    <KeyValueVertical
                        label={i18.status.contractCanisterId}
                        value={<RemoteValue request={certificate}>{(data) => <CopyableUIDComponent uid={data.contract_certificate.contract_canister.toText()} />}</RemoteValue>}
                    />
                    <KeyValueVertical
                        label={i18.status.hubCanister}
                        value={<RemoteValue request={certificate}>{(data) => <CopyableUIDComponent uid={data.contract_certificate.hub_canister.toText()} />}</RemoteValue>}
                    />
                    <KeyValueVertical
                        label={i18.status.deployedBy}
                        value={<RemoteValue request={certificate}>{(data) => <CopyableUIDComponent uid={data.contract_certificate.deployer.toText()} />}</RemoteValue>}
                    />
                    <KeyValueVertical
                        label={i18.status.certifiedWasmHash}
                        value={<RemoteValue request={certificate}>{(data) => <CopyableUIDComponent uid={data.contract_certificate.contract_wasm_hash} />}</RemoteValue>}
                    />
                    {certificate.data?.signature.length === 0 ? <KeyValueVertical label={i18.status.certificate} value={i18.common.unsignedCertificate} /> : null}
                </Flex>
            </Flex>
        </PanelCard>
    );
};
