import {Flex} from 'antd';
import {useMatch} from 'react-router-dom';
import {ViewModeTabs} from './common/ViewModeTabs';
import {AdvancedStatusPanel} from './status/AdvancedStatusPanel';
import {SimpleStatusPanel} from './status/SimpleStatusPanel';

export const StatusEntryPoint = () => {
    const advanced = useMatch('/status/advanced');
    return (
        <Flex vertical gap={16}>
            <ViewModeTabs />
            {advanced ? <AdvancedStatusPanel /> : <SimpleStatusPanel />}
        </Flex>
    );
};
