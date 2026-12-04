import {nonNullish} from '@dfinity/utils';
import {Flex, List, Select, Spin, Typography} from 'antd';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useState} from 'react';
import {Navigate} from 'react-router-dom';
import type {RunReportSummary} from 'src/declarations/contract/contract.did';
import {useAuthContext} from '../../../context/auth/AuthProvider';
import {RunHistoryProvider, useRunHistoryContext} from '../../../context/runReports/RunHistoryProvider';
import type {HistoryFilter} from '../../../context/runReports/useRunHistory';
import {useStorageContext} from '../../../context/storage/StorageProvider';
import {PageLoaderComponent} from '../../widgets/PageLoaderComponent';
import {PanelCard} from '../../widgets/PanelCard';
import {PanelHeader} from '../../widgets/PanelHeader';
import {PanelLoadingComponent} from '../../widgets/PanelLoadingComponent';
import {RequestError} from '../../widgets/alert/RequestError';
import {ReloadIconButton} from '../../widgets/button/ReloadIconButton';
import {spinLoading} from '../../widgets/spinUtils';
import {DataEmptyStub} from '../../widgets/stub/DataEmptyStub';
import {RunListItem} from '../home/run/RunListItem';
import {RunReportModal} from './RunReportModal';

export const HistoryEntryPoint = () => {
    const {identity} = useAuthContext();
    const {state, refresh, fetching} = useStorageContext();
    if (!identity) {
        return <Navigate to="/" replace />;
    }
    switch (state.type) {
        case 'loading':
            return <PageLoaderComponent />;
        case 'notAvailable':
            return <RequestError message={i18.common.error.unableTo} retry={refresh} loading={fetching} />;
        case 'available': {
            switch (state.data.type) {
                case 'Owner':
                    return (
                        <RunHistoryProvider>
                            <HistoryPanel />
                        </RunHistoryProvider>
                    );
                case 'NotActivated':
                case 'NotOwner':
                    return <Navigate to="/" replace />;
                default:
                    return assertNever(state.data);
            }
        }
        default:
            return assertNever(state);
    }
};

const HistoryPanel = () => {
    const {remoteData, feature, fetchRemoteData: refresh, filter, displayedListState, selectFilter, pagination, retentionLimit} = useRunHistoryContext();
    const [selectedRun, setSelectedRun] = useState<bigint>();
    const {inProgress: fetching, loaded} = feature.status;
    const {isError} = feature.error;
    return (
        <PanelCard>
            <Flex vertical gap={16} role="region" aria-label={i18.history.runs}>
                <Flex justify="space-between">
                    <PanelHeader
                        title={i18.history.runs}
                        description={nonNullish(retentionLimit) ? <Typography.Text>{i18.history.retentionLimit(formatInteger(retentionLimit))}</Typography.Text> : undefined}
                    />
                    {!isError && <ReloadIconButton aria-label={i18.history.refreshHistory} onClick={() => void refresh()} loading={fetching} disabled={fetching || !loaded} />}
                </Flex>
                <Flex>
                    <Select<HistoryFilter>
                        popupMatchSelectWidth={false}
                        aria-label={i18.history.filterRunStatus}
                        value={filter}
                        disabled={fetching || !loaded || isError}
                        onChange={selectFilter}
                        options={[
                            {value: 'All', label: i18.history.allRunStatuses},
                            {value: 'Completed', label: i18.home.latestRun.completed},
                            {value: 'Partial', label: i18.home.latestRun.partial},
                            {value: 'Failed', label: i18.home.latestRun.failed}
                        ]}
                    />
                </Flex>
                {isError ? (
                    <RequestError message={i18.common.error.unableTo} retry={refresh} loading={fetching} />
                ) : !loaded ? (
                    <PanelLoadingComponent message={i18.history.loadingHistory} />
                ) : (pagination.total ?? 0) > 0 ? (
                    <List<RunReportSummary>
                        dataSource={remoteData}
                        rowKey={(report) => formatInteger(report.run.id)}
                        pagination={pagination}
                        loading={spinLoading(fetching)}
                        size="small"
                        split
                        renderItem={({run}) => <RunListItem run={run} onViewReport={setSelectedRun} />}
                    />
                ) : (
                    <Spin spinning={fetching} size="small">
                        <DataEmptyStub description={displayedListState.outcome === 'All' ? i18.history.noCompletedRuns : i18.history.noMatchingRuns} />
                    </Spin>
                )}
                {selectedRun !== undefined ? <RunReportModal key={formatInteger(selectedRun)} runId={selectedRun} onClose={() => setSelectedRun(undefined)} /> : null}
            </Flex>
        </PanelCard>
    );
};
