import {Flex, List} from 'antd';
import {RUNS_PATH} from 'frontend/src/constants';
import {useLatestRuns} from 'frontend/src/context/runReports/useLatestRuns';
import {i18} from 'frontend/src/i18';
import {useState} from 'react';
import {Link} from 'react-router-dom';
import {PanelCard} from '../../widgets/PanelCard';
import {PanelHeader} from '../../widgets/PanelHeader';
import {PanelLoadingComponent} from '../../widgets/PanelLoadingComponent';
import {DataEmptyStub} from '../../widgets/stub/DataEmptyStub';
import {ReportLoadError} from '../history/ReportLoadError';
import {RunReportModal} from '../history/RunReportModal';
import {RunListItem} from './run/RunListItem';

export const LatestRunsPanel = ({lastRunId}: {lastRunId?: bigint}) => {
    const [selectedRun, setSelectedRun] = useState<bigint>();
    return (
        <PanelCard>
            <LatestRunsContent key={lastRunId?.toString()} onViewReport={setSelectedRun} />
            {selectedRun !== undefined ? <RunReportModal key={selectedRun.toString()} runId={selectedRun} onClose={() => setSelectedRun(undefined)} /> : null}
        </PanelCard>
    );
};

const LatestRunsContent = ({onViewReport}: {onViewReport: (runId: bigint) => void}) => {
    const {runs, feature, refresh} = useLatestRuns();
    return (
        <Flex vertical gap={16}>
            <Flex align="center" justify="space-between" gap={8}>
                <PanelHeader title={i18.home.latestRun.title} />
                {runs?.length ? (
                    <Link to={RUNS_PATH} className="gf-underline gf-underline-hover gf-noWrap">
                        {i18.home.latestRun.viewAll}
                    </Link>
                ) : null}
            </Flex>
            {feature.error.isError ? (
                <ReportLoadError retry={refresh} loading={feature.status.inProgress} />
            ) : !runs ? (
                <PanelLoadingComponent message={i18.home.latestRun.loading} />
            ) : runs.length ? (
                <List size="small" split dataSource={runs} rowKey={({run}) => run.id.toString()} renderItem={({run}) => <RunListItem run={run} onViewReport={onViewReport} />} />
            ) : (
                <DataEmptyStub description={i18.history.noCompletedRuns} />
            )}
        </Flex>
    );
};
