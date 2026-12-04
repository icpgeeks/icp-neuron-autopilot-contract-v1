import {fromNullable, isNullish, nonNullish} from '@dfinity/utils';
import {Flex, List, Typography} from 'antd';
import {REPORT_BALLOTS_PAGE_SIZE, REPORT_PROPOSALS_PAGE_SIZE} from 'frontend/src/constants';
import {i18} from 'frontend/src/i18';
import {formatDateRelativeTo, formatTimestamp} from 'frontend/src/utils/core/date/format';
import {secondsToMillis} from 'frontend/src/utils/core/date/transform';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import type {FinishedRun, ReportProposal} from 'src/declarations/contract/contract.did';
import {reportActionPresentation} from '../../../context/runReports/reportActionPresentation';
import {reportSourceWarning} from '../../../context/runReports/reportSourceWarning';
import {AbstractPopover} from '../../widgets/AbstractPopover';
import {PanelCard} from '../../widgets/PanelCard';
import {TimestampComponent} from '../../widgets/TimestampComponent';
import {spinLoading} from '../../widgets/spinUtils';
import {ReportActionRow} from './ReportActionRow';
import {ReportCollectionView} from './ReportCollectionView';

export const ReportVoting = ({run, onEvicted}: {run: FinishedRun; onEvicted: () => void}) => (
    <ReportCollectionView
        runId={run.id}
        onEvicted={onEvicted}
        collection={{Proposals: null}}
        pageSize={REPORT_PROPOSALS_PAGE_SIZE}
        emptyText={i18.report.noProposals}
        getWarning={() => reportSourceWarning(run.load_results.proposals.state, 'proposals')}>
        {(page, pagination, loading) => (
            <List
                split={false}
                dataSource={page.records}
                pagination={pagination}
                loading={spinLoading(loading)}
                renderItem={(record) =>
                    'Proposal' in record ? (
                        <List.Item key={record.Proposal.id.toString()}>
                            <ProposalCard proposal={record.Proposal} run={run} onEvicted={onEvicted} />
                        </List.Item>
                    ) : null
                }
            />
        )}
    </ReportCollectionView>
);

const ProposalCard = ({proposal, run, onEvicted}: {proposal: ReportProposal; run: FinishedRun; onEvicted: () => void}) => {
    const title = fromNullable(proposal.title);
    return (
        <PanelCard className="gf-width-100" size="small">
            <Flex vertical gap={16}>
                <Flex vertical gap={4}>
                    <div>
                        <Typography.Text strong className="gf-breakWord">
                            {nonNullish(title) ? title : i18.report.noTitleReceived}
                        </Typography.Text>
                        <span className="gf-ant-color-secondary gf-font-size-smaller">{` #${formatInteger(proposal.id)}`}</span>
                    </div>
                    <span className="gf-ant-color-secondary gf-font-size-smaller">
                        <Flex align="center" gap={8}>
                            <span>{`${i18.report.votingDeadline}`}</span>
                            <Deadline proposal={proposal} finishedAt={run.finished_at} />
                        </Flex>
                    </span>
                </Flex>
                <Flex vertical gap={8}>
                    <ReportCollectionView
                        runId={run.id}
                        onEvicted={onEvicted}
                        collection={{Ballots: {proposal_id: proposal.id}}}
                        pageSize={REPORT_BALLOTS_PAGE_SIZE}
                        emptyText={i18.report.noRecordsInThisSection}>
                        {(page, pagination, loading) => (
                            <List
                                size="small"
                                split={false}
                                dataSource={page.records}
                                pagination={pagination}
                                loading={spinLoading(loading)}
                                renderItem={(record) =>
                                    'Ballot' in record ? (
                                        <ReportActionRow
                                            key={record.Ballot.neuron_id.toString()}
                                            neuronId={record.Ballot.neuron_id}
                                            result={reportActionPresentation(record.Ballot.decision, fromNullable(record.Ballot.action_result), run.fallback_vote)}
                                        />
                                    ) : null
                                }
                            />
                        )}
                    </ReportCollectionView>
                </Flex>
            </Flex>
        </PanelCard>
    );
};

const Deadline = ({proposal, finishedAt}: {proposal: ReportProposal; finishedAt: bigint}) => {
    const seconds = fromNullable(proposal.deadline_timestamp_seconds);
    if (isNullish(seconds)) {
        return <>{i18.common.unavailable}</>;
    }
    return (
        <AbstractPopover
            content={<TimestampComponent value={seconds} unit="seconds" />}
            trigger={['hover', 'click', 'focus']}
            placement="top"
            mouseEnterDelay={0.5}
            body={
                <button type="button" className="gf-relative-run-time gf-noWrap" aria-label={formatTimestamp(seconds, {unit: 'seconds'})}>
                    {formatDateRelativeTo(secondsToMillis(seconds), finishedAt)}
                </button>
            }
        />
    );
};
