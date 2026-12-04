import {Flex, List} from 'antd';
import {i18} from 'frontend/src/i18';
import type {FinishedRun} from 'src/declarations/contract/contract.did';
import {LinkButton} from '../../../widgets/button/LinkButton';
import {RunSummary} from './RunSummary';

export const RunListItem = ({run, onViewReport}: {run: FinishedRun; onViewReport: (runId: bigint) => void}) => (
    <List.Item>
        <Flex vertical gap={16} className="gf-width-100">
            <RunSummary run={run} />
            <div>
                <LinkButton className="gf-underline gf-no-padding" onClick={() => onViewReport(run.id)}>
                    {i18.history.viewReport}
                </LinkButton>
            </div>
        </Flex>
    </List.Item>
);
