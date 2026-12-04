import {ExportOutlined} from '@ant-design/icons';
import type {IcManagementDid} from '@icp-sdk/canisters/ic-management';
import {Flex, Grid, Table, type TableColumnsType} from 'antd';
import {useSystemLogs} from 'frontend/src/context/systemLogs/useSystemLogs';
import {i18} from 'frontend/src/i18';
import {nanosToMillis} from 'frontend/src/utils/core/date/constants';
import {downloadStringsAsFile} from 'frontend/src/utils/core/file/downloadStringsAsFile';
import {jsonStringifyStrict} from 'frontend/src/utils/core/json/json';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {decodeUtf8} from 'frontend/src/utils/core/string/encoding';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useEffect, useMemo} from 'react';
import {EVENTS_PAGE_SIZE} from '../../../../constants';
import {RequestError} from '../../../widgets/alert/RequestError';
import {DefaultButton} from '../../../widgets/button/DefaultButton';
import {ReloadIconButton} from '../../../widgets/button/ReloadIconButton';
import {DateTimeResponsive} from '../../../widgets/DateTimeResponsive';
import {DEFAULT_PAGINATION_CONFIG} from '../../../widgets/pagination/paginationUtils';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelHeader} from '../../../widgets/PanelHeader';
import {PanelLoadingComponent} from '../../../widgets/PanelLoadingComponent';
import {spinLoading} from '../../../widgets/spinUtils';
import {DataEmptyStub} from '../../../widgets/stub/DataEmptyStub';

const columns: TableColumnsType<IcManagementDid.canister_log_record> = [
    {key: 'message', title: i18.report.message, render: (record) => <span style={{whiteSpace: 'pre-wrap'}}>{decodeUtf8(record.content)}</span>},
    {key: 'created', className: 'gf-noWrap', title: i18.common.createdUtc, render: (record) => <DateTimeResponsive timeMillis={nanosToMillis(record.timestamp_nanos)} forceBreakLines />},
    {key: 'id', className: 'gf-noWrap', title: i18.status.id, render: (record) => formatInteger(record.idx)}
];

export const SystemLogsPanel = () => {
    const {state, refresh, fetching, invalidate, getRecordsForExport} = useSystemLogs();
    const breakpoint = Grid.useBreakpoint();
    useEffect(() => {
        void refresh();
        return invalidate;
    }, [refresh, invalidate]);
    const content = useMemo(() => {
        switch (state.type) {
            case 'loading':
                return <PanelLoadingComponent message={i18.status.loadingSystemLogs} />;
            case 'notAvailable':
                return <RequestError message={i18.common.error.unableTo} retry={refresh} loading={fetching} />;
            case 'available':
                return state.data.length > 0 ? (
                    <Table<IcManagementDid.canister_log_record>
                        columns={columns}
                        rowKey={(record) => formatInteger(record.idx)}
                        dataSource={state.data}
                        pagination={{...DEFAULT_PAGINATION_CONFIG, defaultPageSize: EVENTS_PAGE_SIZE, total: state.data.length, disabled: fetching}}
                        loading={spinLoading(fetching)}
                        showSorterTooltip={false}
                        size="small"
                        scroll={{x: 400}}
                    />
                ) : (
                    <DataEmptyStub description={i18.status.noSystemLogs} />
                );
            default:
                return assertNever(state);
        }
    }, [state, refresh, fetching]);
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <Flex justify="space-between">
                    <PanelHeader title={i18.status.systemLogs} />
                    {state.type === 'notAvailable' ? null : (
                        <Flex gap={8}>
                            <DefaultButton
                                icon={<ExportOutlined />}
                                aria-label={i18.status.exportSystemLogs}
                                disabled={fetching || state.type !== 'available' || state.data.length === 0}
                                onClick={() => {
                                    const snapshot = getRecordsForExport();
                                    if (snapshot?.length) {
                                        downloadStringsAsFile(
                                            [...snapshot].reverse().map((record) => jsonStringifyStrict({...record, message: decodeUtf8(record.content)})),
                                            'system-logs.txt'
                                        );
                                    }
                                }}>
                                {breakpoint.xs ? undefined : i18.status.export}
                            </DefaultButton>
                            <ReloadIconButton aria-label={i18.status.refreshSystemLogs} onClick={() => void refresh()} disabled={fetching || state.type === 'loading'} loading={fetching} />
                        </Flex>
                    )}
                </Flex>
                <div>{i18.status.systemLogsRetainedByTheReplica}</div>
                {content}
            </Flex>
        </PanelCard>
    );
};
