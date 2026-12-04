import {LoadingOutlined} from '@ant-design/icons';
import {Result} from 'antd';
import {i18} from 'frontend/src/i18';
import {PanelCard} from '../../../widgets/PanelCard';

export const ContractDetailsLoadingPanel = () => (
    <PanelCard>
        <Result icon={<LoadingOutlined />} title={i18.home.loadingContractDetails} subTitle={<div className="gf-tw-balance" />} />
    </PanelCard>
);
