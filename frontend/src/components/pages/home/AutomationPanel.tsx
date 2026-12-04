import {Badge, Flex, theme} from 'antd';
import {NEURON_LIST_PATHS} from 'frontend/src/constants';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {Link} from 'react-router-dom';
import type {FinishedRun} from 'src/declarations/contract/contract.did';
import {KeyValueRow} from '../../widgets/KeyValueRow';
import {PanelCard} from '../../widgets/PanelCard';
import {PanelHeader} from '../../widgets/PanelHeader';
import {PrimaryButton} from '../../widgets/button/PrimaryButton';
import {RelativeRunTime} from './RelativeRunTime';

type Props = {
    nextRunTime: bigint;
    connectedCount: bigint;
    busy: boolean;
    sending: boolean;
    startRun: () => Promise<void>;
    lastRun?: FinishedRun;
};

export const AutomationPanel = ({nextRunTime, connectedCount, busy, sending, startRun, lastRun}: Props) => {
    const {token} = theme.useToken();
    const count = formatInteger(connectedCount);
    return (
        <PanelCard styles={{body: {paddingBottom: token.paddingMD}}}>
            <Flex vertical gap={16}>
                <PanelHeader
                    title={
                        <>
                            {i18.home.automation} <Badge status="success" aria-hidden />
                        </>
                    }
                />
                <Flex vertical gap={8}>
                    <KeyValueRow
                        label={
                            <Link to={NEURON_LIST_PATHS.Connected} className="gf-underline gf-underline-hover">
                                {i18.neurons.connectedNeurons}
                            </Link>
                        }
                        value={
                            <Link to={NEURON_LIST_PATHS.Connected} className="gf-underline gf-underline-hover" aria-label={i18.home.connectedCount(count)}>
                                {count}
                            </Link>
                        }
                        justify="space-between"
                        align="center"
                        gap={8}
                        wrap
                    />
                    {lastRun ? <KeyValueRow label={i18.home.lastRun} value={<RelativeRunTime timeMillis={lastRun.finished_at} />} justify="space-between" align="center" gap={8} wrap /> : null}
                    <KeyValueRow label={i18.home.nextRun} value={<RelativeRunTime timeMillis={nextRunTime} />} justify="space-between" align="center" gap={8} wrap />
                </Flex>
                <PrimaryButton block loading={sending} disabled={busy} onClick={() => void startRun()}>
                    {i18.home.runManually}
                </PrimaryButton>
            </Flex>
        </PanelCard>
    );
};
