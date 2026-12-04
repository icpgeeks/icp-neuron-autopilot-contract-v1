import {Flex} from 'antd';
import {i18} from 'frontend/src/i18';
import {PanelCard} from '../../widgets/PanelCard';
import {PanelHeader} from '../../widgets/PanelHeader';
import {ErrorAlertWithAction} from '../../widgets/alert/ErrorAlertWithAction';
import {DefaultButton} from '../../widgets/button/DefaultButton';

export const AutomationStateError = ({retry, loading}: {retry: () => Promise<void>; loading: boolean}) => (
    <PanelCard>
        <Flex vertical gap={16}>
            <PanelHeader title={i18.home.automation} />
            <ErrorAlertWithAction
                message={i18.common.error.unableTo}
                action={
                    <DefaultButton block onClick={() => void retry()} loading={loading} disabled={loading}>
                        {i18.common.button.retryButton}
                    </DefaultButton>
                }
            />
        </Flex>
    </PanelCard>
);
