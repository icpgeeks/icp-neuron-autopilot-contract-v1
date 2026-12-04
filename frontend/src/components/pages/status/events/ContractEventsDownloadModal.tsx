import {Flex, Modal} from 'antd';
import {useId} from 'react';
import {useContractEventsDownload, type ContractEventsDownloadFailure} from '../../../../context/contractEvents/useContractEventsDownload';
import {i18} from '../../../../i18';
import {formatInteger} from '../../../../utils/core/number/format';
import {ModalTitle} from '../../../widgets/ModalTitle';
import {ErrorAlert} from '../../../widgets/alert/ErrorAlert';
import {RequestError} from '../../../widgets/alert/RequestError';
import {DefaultButton} from '../../../widgets/button/DefaultButton';
import {PrimaryButton} from '../../../widgets/button/PrimaryButton';
import {DEFAULT_MODAL_PROPS, MODAL_BUTTON_GAP, MODAL_CONTENT_GAP} from '../../../widgets/modalUtils';

const failureMessages: Record<ContractEventsDownloadFailure, string> = {
    access: i18.status.contractEventsDownload.access,
    response: i18.status.contractEventsDownload.response,
    replySize: i18.status.contractEventsDownload.replySize,
    range: i18.status.contractEventsDownload.range,
    evicted: i18.status.contractEventsDownload.evicted,
    serialization: i18.status.contractEventsDownload.serialization,
    fileSize: i18.status.contractEventsDownload.fileSize,
    storage: i18.status.contractEventsDownload.storage
};

export const ContractEventsDownloadModal = ({onClose}: {onClose: () => void}) => {
    const {state, download, retry, save, cancel} = useContractEventsDownload();
    const titleId = useId();
    const progress = 'progress' in state ? state.progress : undefined;
    const ready = state.type === 'ready';
    const canDownload = state.type === 'idle' || (state.type === 'failed' && state.reason === 'evicted');
    const close = () => {
        cancel();
        onClose();
    };

    return (
        <Modal {...DEFAULT_MODAL_PROPS} open onCancel={close} aria-labelledby={titleId}>
            <Flex vertical gap={MODAL_CONTENT_GAP}>
                <Flex vertical gap={MODAL_CONTENT_GAP}>
                    <ModalTitle id={titleId}>{i18.status.contractEventsDownload.title}</ModalTitle>
                    <Flex vertical gap={8}>
                        {state.type === 'failed' ? null : (
                            <div role="status">
                                {progress === undefined
                                    ? i18.status.contractEventsDownload.description
                                    : i18.status.contractEventsDownload.progress(formatInteger(progress.completed), formatInteger(progress.total))}
                            </div>
                        )}
                        {state.type === 'retry' ? <RequestError message={i18.status.contractEventsDownload.readFailed} retry={retry} /> : null}
                        {state.type === 'failed' ? <ErrorAlert message={failureMessages[state.reason]} /> : null}
                        {ready && state.saveFailed ? <ErrorAlert message={i18.status.contractEventsDownload.saveFailed} /> : null}
                    </Flex>
                </Flex>
                <Flex gap={MODAL_BUTTON_GAP}>
                    <DefaultButton className="gf-flex-auto" onClick={close}>
                        {i18.common.button.cancelButton}
                    </DefaultButton>
                    <PrimaryButton className="gf-flex-auto" loading={state.type === 'downloading'} disabled={!ready && !canDownload} onClick={ready ? save : download}>
                        {ready ? i18.status.contractEventsDownload.save : i18.status.contractEventsDownload.download}
                    </PrimaryButton>
                </Flex>
            </Flex>
        </Modal>
    );
};
