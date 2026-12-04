import {Flex, Modal} from 'antd';
import {useId} from 'react';
import {useAuthContext} from '../../../context/auth/AuthProvider';
import {i18} from '../../../i18';
import {ModalTitle} from '../../widgets/ModalTitle';
import {DefaultButton} from '../../widgets/button/DefaultButton';
import {PrimaryButton} from '../../widgets/button/PrimaryButton';
import {DEFAULT_MODAL_PROPS, MODAL_BUTTON_GAP, MODAL_CONTENT_GAP} from '../../widgets/modalUtils';

export const DisconnectModal = ({onClose}: {onClose: () => void}) => {
    const {identity, busy, logout} = useAuthContext();
    const titleId = useId();
    const close = () => {
        if (!busy) {
            onClose();
        }
    };
    const disconnect = async () => {
        if (busy || !identity) {
            return;
        }
        await logout();
        onClose();
    };
    return (
        <Modal {...DEFAULT_MODAL_PROPS} open onCancel={close} aria-labelledby={titleId}>
            <Flex vertical gap={MODAL_CONTENT_GAP}>
                <Flex vertical gap={MODAL_CONTENT_GAP}>
                    <ModalTitle id={titleId}>{i18.auth.disconnect}</ModalTitle>
                    <div>{i18.toolbar.doYouWantToDisconnect}</div>
                </Flex>
                <Flex gap={MODAL_BUTTON_GAP}>
                    <DefaultButton className="gf-flex-auto" disabled={busy} onClick={close}>
                        {i18.common.button.cancelButton}
                    </DefaultButton>
                    <PrimaryButton className="gf-flex-auto" danger loading={busy} disabled={busy || !identity} onClick={() => void disconnect()}>
                        {i18.auth.disconnect}
                    </PrimaryButton>
                </Flex>
            </Flex>
        </Modal>
    );
};
