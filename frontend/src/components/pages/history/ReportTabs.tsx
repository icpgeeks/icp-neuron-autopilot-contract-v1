import {Tabs} from 'antd';
import {i18} from 'frontend/src/i18';
import type {RunReportSummary} from 'src/declarations/contract/contract.did';
import {ReportFollowing} from './ReportFollowing';
import {ReportOverview} from './ReportOverview';
import {ReportVoting} from './ReportVoting';

export const ReportTabs = ({report, onEvicted}: {report: RunReportSummary; onEvicted: () => void}) => (
    <Tabs
        items={[
            {key: 'overview', label: i18.report.overview, children: <ReportOverview report={report} />},
            {key: 'voting', label: i18.common.voting, children: <ReportVoting run={report.run} onEvicted={onEvicted} />},
            {key: 'following', label: i18.report.following, children: <ReportFollowing report={report} onEvicted={onEvicted} />}
        ]}
    />
);
