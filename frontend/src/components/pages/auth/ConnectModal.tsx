import {ExportOutlined} from '@ant-design/icons';
import {Checkbox, Flex, Grid, Modal} from 'antd';
import {useId, type PropsWithChildren} from 'react';
import {EXTERNAL_LINKS} from '../../../constants';
import {useConnectModalForm} from '../../../context/auth/useConnectModalForm';
import {i18} from '../../../i18';
import {ModalTitle} from '../../widgets/ModalTitle';
import {DefaultButton} from '../../widgets/button/DefaultButton';
import {PrimaryButton} from '../../widgets/button/PrimaryButton';
import {DEFAULT_MODAL_PROPS, MODAL_BUTTON_GAP, MODAL_CONTENT_GAP} from '../../widgets/modalUtils';

export const ConnectModal = ({onClose}: {onClose: () => void}) => {
    const {agreements, setAgreement, canConnect, busy, connect} = useConnectModalForm();
    const breakpoint = Grid.useBreakpoint();
    const titleId = useId();
    const checkboxClassName = breakpoint.xs ? 'gf-checkbox-mobile' : undefined;
    return (
        <Modal {...DEFAULT_MODAL_PROPS} open onCancel={onClose} aria-labelledby={titleId}>
            <Flex vertical gap={MODAL_CONTENT_GAP}>
                <ModalTitle id={titleId}>{i18.auth.connectConfirmation.title}</ModalTitle>
                <div>{i18.auth.connectConfirmation.description}</div>
                <Checkbox className={checkboxClassName} checked={agreements.validation} disabled={busy} onChange={(event) => setAgreement('validation', event.target.checked)}>
                    {i18.auth.connectConfirmation.validationPrefix}
                    <AgreementLink href={EXTERNAL_LINKS.validation}>{i18.auth.connectConfirmation.validationLink}</AgreementLink>
                </Checkbox>
                <Checkbox className={checkboxClassName} checked={agreements.faq} disabled={busy} onChange={(event) => setAgreement('faq', event.target.checked)}>
                    {i18.auth.connectConfirmation.faqPrefix}
                    <AgreementLink href={EXTERNAL_LINKS.faq}>{i18.auth.connectConfirmation.faqLink}</AgreementLink>
                </Checkbox>
                <Checkbox className={checkboxClassName} checked={agreements.termsOfUse} disabled={busy} onChange={(event) => setAgreement('termsOfUse', event.target.checked)}>
                    {i18.auth.connectConfirmation.termsOfUsePrefix}
                    <AgreementLink href={EXTERNAL_LINKS.termsOfUse}>{i18.auth.connectConfirmation.termsOfUseLink}</AgreementLink>
                </Checkbox>
                <Checkbox className={checkboxClassName} checked={agreements.risks} disabled={busy} onChange={(event) => setAgreement('risks', event.target.checked)}>
                    {i18.auth.connectConfirmation.risksPrefix}
                    <AgreementLink href={EXTERNAL_LINKS.risks}>{i18.auth.connectConfirmation.risksLink}</AgreementLink>
                </Checkbox>
                <Flex vertical gap={MODAL_BUTTON_GAP}>
                    <PrimaryButton className="gf-multiline-button" loading={busy} disabled={!canConnect} onClick={() => void connect()}>
                        {i18.auth.connectConfirmation.connectButton}
                    </PrimaryButton>
                    <DefaultButton disabled={busy} onClick={onClose}>
                        {i18.common.button.cancelButton}
                    </DefaultButton>
                </Flex>
            </Flex>
        </Modal>
    );
};

const AgreementLink = ({href, children}: PropsWithChildren<{href: string}>) => (
    <span className="gf-noWrap">
        <a href={href} className="gf-underline gf-underline-hover" target="_blank" rel="noreferrer" onClick={(event) => event.stopPropagation()}>
            {children}
        </a>{' '}
        <ExportOutlined className="gf-font-size-smaller" />
    </span>
);
