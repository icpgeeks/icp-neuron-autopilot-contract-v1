import {fromNullable} from '@dfinity/utils';
import {List} from 'antd';
import {REPORT_FOLLOWING_PAGE_SIZE} from 'frontend/src/constants';
import {i18} from 'frontend/src/i18';
import type {RunReportSummary} from 'src/declarations/contract/contract.did';
import {reportActionPresentation} from '../../../context/runReports/reportActionPresentation';
import {reportFollowingWarning} from '../../../context/runReports/reportSourceWarning';
import {spinLoading} from '../../widgets/spinUtils';
import {ReportActionRow} from './ReportActionRow';
import {ReportCollectionView} from './ReportCollectionView';

export const ReportFollowing = ({report, onEvicted}: {report: RunReportSummary; onEvicted: () => void}) => (
    <ReportCollectionView
        runId={report.run.id}
        onEvicted={onEvicted}
        collection={{Following: null}}
        pageSize={REPORT_FOLLOWING_PAGE_SIZE}
        emptyText={i18.report.noConnectedNeuronsAtStart}
        getWarning={() => reportFollowingWarning(report)}>
        {(page, pagination, loading) => (
            <List
                size="small"
                split={false}
                dataSource={page.records}
                pagination={pagination}
                loading={spinLoading(loading)}
                renderItem={(record) =>
                    'Neuron' in record ? (
                        <ReportActionRow
                            key={record.Neuron.id.toString()}
                            neuronId={record.Neuron.id}
                            result={reportActionPresentation(record.Neuron.refresh_decision, fromNullable(record.Neuron.action_result))}
                        />
                    ) : null
                }
            />
        )}
    </ReportCollectionView>
);
