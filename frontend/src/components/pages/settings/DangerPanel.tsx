import {Alert, Flex} from 'antd';
import {i18} from 'frontend/src/i18';
import {PanelHeader} from '../../widgets/PanelHeader';
import {HubUpgradesBlock} from './HubUpgradesBlock';

export const DangerPanel = () => (
    <Alert
        type="error"
        showIcon={false}
        message={
            <Flex vertical gap={32} style={{padding: 12}}>
                <PanelHeader danger title={i18.settings.dangerZone} description={i18.settings.dangerZoneDescription} />
                <HubUpgradesBlock />
            </Flex>
        }
    />
);
