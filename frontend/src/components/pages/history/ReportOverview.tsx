import {Flex} from 'antd';
import type {RunReportSummary} from 'src/declarations/contract/contract.did';
import {RunMetrics} from '../home/run/RunSummary';

export const ReportOverview = ({report}: {report: RunReportSummary}) => (
    <Flex vertical gap={8}>
        <RunMetrics run={report.run} />
    </Flex>
);
