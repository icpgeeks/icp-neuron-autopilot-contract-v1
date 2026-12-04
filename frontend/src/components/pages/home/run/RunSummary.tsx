import {Flex} from 'antd';
import {latestRunActions, latestRunLoaded, latestRunOutcome, type LatestRunValue} from 'frontend/src/context/storage/latestRunPresentation';
import {runOriginLabel} from 'frontend/src/context/storage/runLabels';
import {i18} from 'frontend/src/i18';
import {formatTimestamp} from 'frontend/src/utils/core/date/format';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import type {FinishedRun} from 'src/declarations/contract/contract.did';
import {KeyValueRow} from '../../../widgets/KeyValueRow';

export const RunSummary = ({run}: {run: FinishedRun}) => (
    <Flex vertical gap={8}>
        <Metric label={i18.home.latestRun.status} value={latestRunOutcome(run.outcome)} />
        <Metric label={i18.history.date} value={{label: formatTimestamp(run.started_at)}} />
        <Metric label={i18.home.latestRun.type} value={{label: runOriginLabel(run.origin)}} />
        <RunMetrics run={run} />
    </Flex>
);

export const RunMetrics = ({run}: {run: FinishedRun}) => (
    <>
        <Metric label={i18.home.latestRun.eligibleNeurons} value={run.connected_count === 0n ? {label: formatInteger(0n)} : latestRunLoaded(run.load_results.neurons, run.eligible_neurons ?? null)} />
        <Metric label={i18.home.latestRun.proposalsReviewed} value={latestRunLoaded(run.load_results.proposals)} />
        <Metric label={i18.home.latestRun.fallbackVotes} value={latestRunActions(run.action_results.voting)} />
        <Metric label={i18.home.latestRun.followingConfirmations} value={latestRunActions(run.action_results.refresh)} />
    </>
);

const Metric = ({label, value}: {label: string; value: LatestRunValue}) => (
    <KeyValueRow label={label} justify="space-between" align="start" gap={8} wrap value={<span className={value.className}>{value.label}</span>} />
);
