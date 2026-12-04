import {ExportOutlined} from '@ant-design/icons';
import {Flex, Grid, Table, type TableColumnsType} from 'antd';
import {i18} from 'frontend/src/i18';
import {formatDateTime} from 'frontend/src/utils/core/date/format';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {useEffect} from 'react';
import {EVENTS_PAGE_SIZE} from '../../../../constants';
import {LoggerEventsProvider, useLoggerEventsContext} from '../../../../context/logger/LoggerEventsProvider';
import {downloadStringsAsFile} from '../../../../utils/core/file/downloadStringsAsFile';
import {jsonStringify} from '../../../../utils/core/json/json';
import {safeSerializeLogEntry, type LogEntry} from '../../../../utils/logger/Logger';
import {DateTimeResponsive} from '../../../widgets/DateTimeResponsive';
import {DebugPopupWithData} from '../../../widgets/DebugPopupWithData';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelHeader} from '../../../widgets/PanelHeader';
import {PanelLoadingComponent} from '../../../widgets/PanelLoadingComponent';
import {RequestError} from '../../../widgets/alert/RequestError';
import {DefaultButton} from '../../../widgets/button/DefaultButton';
import {ReloadIconButton} from '../../../widgets/button/ReloadIconButton';
import {DEFAULT_PAGINATION_CONFIG} from '../../../widgets/pagination/paginationUtils';
import {spinLoading} from '../../../widgets/spinUtils';
import {DataEmptyStub} from '../../../widgets/stub/DataEmptyStub';

const columns: TableColumnsType<LogEntry> = [
    {key: 'message', title: i18.report.message, render: (record) => record.message},
    {
        key: 'created',
        title: i18.common.createdUtc,
        render: (record) => <DateTimeResponsive timeMillis={record.timestampMillis} forceBreakLines />,
        sorter: (a, b) => a.timestampMillis - b.timestampMillis,
        className: 'gf-noWrap'
    },
    {key: 'level', title: i18.status.level, render: (record) => record.level, className: 'gf-noWrap'},
    {key: 'prefix', title: i18.status.prefix, render: (record) => record.prefix, className: 'gf-noWrap'},
    {key: 'uid', title: i18.status.id, render: (record) => record.uid, className: 'gf-noWrap'},
    {key: 'debug', width: '1%', render: (record) => <BrowserEventDetails record={record} />}
];

const BrowserEventDetails = ({record}: {record: LogEntry}) => {
    const {getEventsForExport} = useLoggerEventsContext();
    return <DebugPopupWithData title={i18.status.eventId(formatInteger(record.uid))} data={record} placement="left" canCopy={() => getEventsForExport() !== undefined} />;
};

export const LoggerEventsPanel = () => (
    <LoggerEventsProvider>
        <Panel />
    </LoggerEventsProvider>
);

const Panel = () => {
    const {events: loadedEvents, feature, refresh, invalidate, getEventsForExport} = useLoggerEventsContext();
    useEffect(() => {
        void refresh();
        return invalidate;
    }, [refresh, invalidate]);
    const {loaded, inProgress} = feature.status;
    const {isError} = feature.error;
    const events = loadedEvents ?? [];
    const breakpoint = Grid.useBreakpoint();
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <Flex justify="space-between">
                    <PanelHeader title={i18.status.browserEvents} />
                    {isError ? null : (
                        <Flex gap={8}>
                            <DefaultButton
                                icon={<ExportOutlined />}
                                aria-label={i18.status.exportBrowserEvents}
                                disabled={!loaded || inProgress}
                                onClick={() => {
                                    const snapshot = getEventsForExport();
                                    if (snapshot === undefined) {
                                        return;
                                    }
                                    downloadStringsAsFile(
                                        [...snapshot].reverse().map((entry) => jsonStringify({...safeSerializeLogEntry(entry), date: formatDateTime(entry.timestampMillis)})),
                                        'browser-events.txt'
                                    );
                                }}>
                                {breakpoint.xs ? undefined : i18.status.export}
                            </DefaultButton>
                            <ReloadIconButton aria-label={i18.status.refreshBrowserEvents} disabled={!loaded || inProgress} loading={inProgress} onClick={() => void refresh()} />
                        </Flex>
                    )}
                </Flex>
                <div>{i18.status.localEventsFromThisBrowserSession}</div>
                {!loaded ? (
                    <PanelLoadingComponent message={i18.status.loadingBrowserEvents} />
                ) : isError ? (
                    <RequestError message={i18.common.error.unableTo} retry={refresh} loading={inProgress} />
                ) : events.length > 0 ? (
                    <Table<LogEntry>
                        columns={columns}
                        rowKey="uid"
                        dataSource={events}
                        pagination={{...DEFAULT_PAGINATION_CONFIG, defaultPageSize: EVENTS_PAGE_SIZE, total: events.length, disabled: inProgress}}
                        loading={spinLoading(inProgress)}
                        showSorterTooltip={false}
                        size="small"
                        scroll={{x: 800}}
                    />
                ) : (
                    <DataEmptyStub description={i18.status.noBrowserEvents} />
                )}
            </Flex>
        </PanelCard>
    );
};
