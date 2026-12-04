import {Flex, Form} from 'antd';
import {i18} from 'frontend/src/i18';
import type {useActivateContract} from '../../../context/contract/useActivateContract';
import {PanelCard} from '../../widgets/PanelCard';
import {PanelHeader} from '../../widgets/PanelHeader';
import {ErrorAlert} from '../../widgets/alert/ErrorAlert';
import {PrimaryButton} from '../../widgets/button/PrimaryButton';
import {InputFormItem} from '../../widgets/form/inputFormItem/InputFormItem';

export const ActivationPanel = ({activation}: {activation: ReturnType<typeof useActivateContract>}) => {
    const {code, setCode, busy, error, activate, canActivate} = activation;
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <PanelHeader title={i18.home.activateContract} />
                <div>{i18.home.activationDescription}</div>
                <Form layout="vertical" onFinish={() => void activate()}>
                    <InputFormItem label={i18.home.activationCode} placeholder={i18.home.enterActivationCode} value={code} setValue={(value) => setCode(value ?? '')} disabled={busy} />
                    <Flex vertical gap={16}>
                        {error ? <ErrorAlert message={error} /> : null}
                        <PrimaryButton htmlType="submit" loading={busy} disabled={!canActivate}>
                            {i18.home.activateContract}
                        </PrimaryButton>
                    </Flex>
                </Form>
            </Flex>
        </PanelCard>
    );
};
