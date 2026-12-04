import {Menu} from 'antd';
import {i18} from 'frontend/src/i18';
import {useMatch, useNavigate} from 'react-router-dom';

export const ViewModeTabs = () => {
    const navigate = useNavigate();
    const advanced = useMatch('/status/advanced');
    return (
        <Menu
            mode="horizontal"
            selectedKeys={[advanced ? 'advanced' : 'simple']}
            items={[
                {key: 'simple', label: i18.status.simple},
                {key: 'advanced', label: i18.status.advanced}
            ]}
            onClick={({key}) => navigate(key === 'advanced' ? '/status/advanced' : '/status')}
        />
    );
};
