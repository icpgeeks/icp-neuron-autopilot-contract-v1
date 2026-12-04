import {Flex} from 'antd';
import {NEURON_LIST_PATHS} from 'frontend/src/constants';
import {useCurrentCanisterIdContext} from 'frontend/src/context/canisterId/CurrentCanisterIdProvider';
import {i18} from 'frontend/src/i18';
import {useNavigate} from 'react-router-dom';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelHeader} from '../../../widgets/PanelHeader';
import {PrimaryButton} from '../../../widgets/button/PrimaryButton';
import {TextAreaReadonlyFormItemRow} from '../../../widgets/form/textareaFormItem/TextAreaReadonlyFormItemRow';

export const ConnectNeuronsPanel = () => {
    const {canisterId} = useCurrentCanisterIdContext();
    const navigate = useNavigate();
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <PanelHeader title={i18.neurons.connectNeurons} />
                {canisterId ? <TextAreaReadonlyFormItemRow label={i18.neurons.findHotkeyInstructions} value={canisterId.toText()} /> : null}
                <PrimaryButton block onClick={() => navigate(NEURON_LIST_PATHS.Found)}>
                    {i18.neurons.findNeurons}
                </PrimaryButton>
            </Flex>
        </PanelCard>
    );
};
