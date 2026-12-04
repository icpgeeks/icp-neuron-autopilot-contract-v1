import {Flex, Modal} from 'antd';
import {useHubUpgradePermissionContext} from 'frontend/src/context/contract/HubUpgradePermissionProvider';
import {i18} from 'frontend/src/i18';
import {useId, useRef} from 'react';
import {ExternalLinkToFAQAsQuestionMark} from '../../widgets/ExternalLinkToFAQAsQuestionMark';
import {ModalTitle} from '../../widgets/ModalTitle';
import {WarningAlert} from '../../widgets/alert/WarningAlert';
import {DefaultButton} from '../../widgets/button/DefaultButton';
import {PrimaryButton} from '../../widgets/button/PrimaryButton';
import {DEFAULT_MODAL_PROPS, MODAL_BUTTON_GAP, MODAL_CONTENT_GAP} from '../../widgets/modalUtils';
import {HubUpgradeFeedback} from './HubUpgradeFeedback';

export const UpgradeModeModal = ({enabled, onClose}: {enabled: boolean; onClose: () => void}) => {
    const {permission, feedback, outcome, disabled, busy, sending, setPermission} = useHubUpgradePermissionContext();
    const titleId = useId();
    const pending = useRef(false);
    const canConfirm = !disabled && permission.type === 'available' && permission.enabled !== enabled;
    const loadingOnly = permission.type === 'loading' && !sending;
    const canRetryAfterRejection = feedback.type === 'commandError' && outcome?.type === 'error' && canConfirm;
    const showWarning = enabled && (feedback.type === 'none' || (feedback.type === 'loading' && permission.type === 'available') || canRetryAfterRejection);
    const close = () => {
        if (!busy && !pending.current) {
            onClose();
        }
    };
    const confirm = async () => {
        if (!canConfirm || pending.current) {
            return;
        }
        pending.current = true;
        try {
            const result = await setPermission(enabled);
            if (result?.type === 'success') {
                onClose();
            }
        } finally {
            pending.current = false;
        }
    };
    return (
        <Modal {...DEFAULT_MODAL_PROPS} open onCancel={close} aria-labelledby={titleId}>
            <Flex vertical gap={MODAL_CONTENT_GAP}>
                <ModalTitle id={titleId}>{i18.settings.upgradeMode.title}</ModalTitle>
                {loadingOnly ? (
                    <HubUpgradeFeedback />
                ) : (
                    <>
                        <div>{enabled ? i18.settings.upgradeMode.enableQuestion : i18.settings.upgradeMode.disableQuestion}</div>
                        {showWarning ? (
                            <WarningAlert
                                message={
                                    <Flex gap={16} justify="space-between" align="flex-start">
                                        <span>{i18.settings.upgradeMode.warning}</span>
                                        <ExternalLinkToFAQAsQuestionMark label={i18.settings.upgradeMode.title} fragment="upgrade" />
                                    </Flex>
                                }
                            />
                        ) : null}
                        {feedback.type !== 'loading' ? <HubUpgradeFeedback /> : null}
                        <Flex gap={MODAL_BUTTON_GAP}>
                            <DefaultButton className="gf-flex-auto" disabled={busy} onClick={close}>
                                {i18.common.button.cancelButton}
                            </DefaultButton>
                            <PrimaryButton className="gf-flex-auto" danger loading={sending} disabled={!canConfirm} onClick={() => void confirm()}>
                                {enabled ? i18.settings.upgradeMode.enable : i18.settings.upgradeMode.disable}
                            </PrimaryButton>
                        </Flex>
                    </>
                )}
            </Flex>
        </Modal>
    );
};
