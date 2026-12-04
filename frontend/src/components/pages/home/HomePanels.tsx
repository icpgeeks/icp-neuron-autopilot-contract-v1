import {Flex} from 'antd';
import type {FinishedRun, RunStatistics} from 'src/declarations/contract/contract.did';
import {useStorageContext} from '../../../context/storage/StorageProvider';
import {useStartRun} from '../../../context/storage/useStartRun';
import {AutomationPanel} from './AutomationPanel';
import {AutomationStateError} from './AutomationStateError';
import {LatestRunsPanel} from './LatestRunsPanel';
import {OverviewPanel} from './OverviewPanel';
import {ConnectNeuronsPanel} from './neurons/ConnectNeuronsPanel';

type Props = {nextRunTime: bigint; lastRun?: FinishedRun; connectedCount: bigint; statistics: RunStatistics};

export const HomePanels = ({nextRunTime, lastRun, connectedCount, statistics}: Props) => {
    const {fetching, retry} = useStorageContext();
    const run = useStartRun();
    const retryAutomation = async () => {
        await retry();
        run.clearError();
    };
    return (
        <Flex vertical gap={16}>
            <ConnectNeuronsPanel />
            {run.error ? (
                <AutomationStateError retry={retryAutomation} loading={fetching || run.busy} />
            ) : (
                <AutomationPanel nextRunTime={nextRunTime} lastRun={lastRun} connectedCount={connectedCount} busy={run.busy} sending={run.sending} startRun={run.startRun} />
            )}
            <OverviewPanel statistics={statistics} />
            <LatestRunsPanel lastRunId={lastRun?.id} />
        </Flex>
    );
};
