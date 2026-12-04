import {Col, Flex, Row, Typography, theme} from 'antd';
import {runPartOutcome} from 'frontend/src/context/storage/latestRunPresentation';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import type {RunStatistics} from 'src/declarations/contract/contract.did';
import {PanelCard} from '../../widgets/PanelCard';
import {PanelHeader} from '../../widgets/PanelHeader';

export const OverviewPanel = ({statistics}: {statistics: RunStatistics}) => {
    const {token} = theme.useToken();
    const totals = [
        {label: i18.home.latestRun.completed, count: statistics.completed, outcome: runPartOutcome({Success: null})},
        {label: i18.home.latestRun.partial, count: statistics.partial, outcome: runPartOutcome({PartialSuccess: null})},
        {label: i18.home.latestRun.failed, count: statistics.failed, outcome: runPartOutcome({Failed: null})}
    ];
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <PanelHeader title={i18.report.overview} />
                <Row gutter={[8, 8]}>
                    {totals.map(({label, count, outcome}) => (
                        <Col key={label} xs={12} sm={8}>
                            <Flex vertical justify="space-between" gap={4} style={{height: '100%', background: token.colorFillAlter, borderRadius: token.borderRadius, padding: token.paddingSM}}>
                                <Typography.Text type="secondary" className="gf-font-size-small gf-all-caps">
                                    {label}
                                </Typography.Text>
                                <Typography.Title level={3}>
                                    <span className={count > 0n ? outcome.className : undefined}>{formatInteger(count)}</span>
                                </Typography.Title>
                            </Flex>
                        </Col>
                    ))}
                </Row>
            </Flex>
        </PanelCard>
    );
};
