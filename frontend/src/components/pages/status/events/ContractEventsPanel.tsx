import {DownloadOutlined} from '@ant-design/icons';
import {Flex, Grid, Table, type TableColumnsType} from 'antd';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {useState} from 'react';
import type {IdentifiedStorageEvent} from 'src/declarations/contract/contract.did';
import {ContractEventsProvider, useContractEventsContext} from '../../../../context/contractEvents/ContractEventsProvider';
import {getSingleEntryUnion} from '../../../../utils/core/typescript/typescriptAddons';
import {RequestError} from '../../../widgets/alert/RequestError';
import {DefaultButton} from '../../../widgets/button/DefaultButton';
import {ReloadIconButton} from '../../../widgets/button/ReloadIconButton';
import {DateTimeResponsive} from '../../../widgets/DateTimeResponsive';
import {DebugPopupWithData} from '../../../widgets/DebugPopupWithData';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelHeader} from '../../../widgets/PanelHeader';
import {PanelLoadingComponent} from '../../../widgets/PanelLoadingComponent';
import {spinLoading} from '../../../widgets/spinUtils';
import {DataEmptyStub} from '../../../widgets/stub/DataEmptyStub';
import {ContractEventsDownloadModal} from './ContractEventsDownloadModal';

const columns: TableColumnsType<IdentifiedStorageEvent> = [
    {key: 'event', className: 'gf-noWrap', title: i18.status.event, render: (record: IdentifiedStorageEvent) => getSingleEntryUnion(record.event)?.type},
    {key: 'created', className: 'gf-noWrap', title: i18.common.createdUtc, render: (record) => <DateTimeResponsive timeMillis={record.time} forceBreakLines />},
    {key: 'debug', width: '1%', render: (record) => <DebugPopupWithData title={i18.status.eventId(formatInteger(record.id))} data={record} placement="left" />}
];

export const ContractEventsPanel = () => (
    <ContractEventsProvider>
        <Panel />
    </ContractEventsProvider>
);

const Panel = () => {
    const {remoteData, feature, fetchRemoteData: refresh, pagination} = useContractEventsContext();
    const {inProgress: fetching, loaded} = feature.status;
    const {isError} = feature.error;
    const [downloadOpen, setDownloadOpen] = useState(false);
    const breakpoint = Grid.useBreakpoint();
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <Flex justify="space-between" align="start" gap={8}>
                    <PanelHeader title={i18.status.contractEvents} />
                    <Flex gap={8} flex="none">
                        <DefaultButton aria-label={i18.status.contractEventsDownload.open} icon={breakpoint.xs ? <DownloadOutlined /> : undefined} onClick={() => setDownloadOpen(true)}>
                            {breakpoint.xs ? undefined : i18.status.contractEventsDownload.open}
                        </DefaultButton>
                        {isError ? null : <ReloadIconButton aria-label={i18.status.refreshContractEvents} onClick={() => void refresh()} disabled={fetching || !loaded} loading={fetching} />}
                    </Flex>
                </Flex>
                <div>{i18.status.eventsStoredByTheContract}</div>
                {!loaded ? (
                    <PanelLoadingComponent message={i18.status.loadingEvents} />
                ) : isError ? (
                    <RequestError message={i18.common.error.unableTo} retry={refresh} loading={fetching} />
                ) : (pagination.total ?? 0) > 0 ? (
                    <Table<IdentifiedStorageEvent>
                        columns={columns}
                        rowKey={(record) => record.id.toString()}
                        dataSource={remoteData}
                        pagination={pagination}
                        loading={spinLoading(fetching)}
                        showSorterTooltip={false}
                        size="small"
                        scroll={{x: 400}}
                    />
                ) : (
                    <DataEmptyStub description={i18.status.noContractEvents} />
                )}
            </Flex>
            {downloadOpen ? <ContractEventsDownloadModal onClose={() => setDownloadOpen(false)} /> : null}
        </PanelCard>
    );
};
