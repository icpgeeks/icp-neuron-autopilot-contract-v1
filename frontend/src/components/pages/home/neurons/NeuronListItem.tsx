import {fromNullable, nonNullish} from '@dfinity/utils';
import {Flex, Typography} from 'antd';
import {formatNeuronMaturity, formatNeuronNetStake, getNeuronDissolveDelayFormatted, getNeuronStateLabel} from 'frontend/src/context/neurons/neuronPresentation';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import type {ReactNode} from 'react';
import type {NeuronInfo, NeuronInformation} from 'src/declarations/contract/contract.did';
import {CopyableUIDComponent} from '../../../widgets/uid/CopyableUIDComponent';
import {NeuronInfoModalRenderer} from './NeuronInfoModalRenderer';
import {NeuronStateIcon} from './NeuronStateIcon';

type Props = ({record: NeuronInformation} | {id: bigint; info?: NeuronInfo}) & {actions?: ReactNode};

export const NeuronListItem = (props: Props) => {
    const record = 'record' in props ? props.record : undefined;
    const id = 'record' in props ? props.record.id : props.id;
    const info = 'record' in props ? fromNullable(props.record.info) : props.info;
    const delay = nonNullish(info) ? getNeuronDissolveDelayFormatted(info.state, info.dissolve_delay_seconds) : undefined;
    const details = record ? <NeuronInfoModalRenderer record={record} /> : null;
    return (
        <Flex vertical gap={props.actions ? 16 : 4}>
            <Flex vertical gap={4}>
                <Typography.Title level={4}>{record ? formatNeuronNetStake(record) : '−'}</Typography.Title>
                <Flex vertical className="gf-ant-color-secondary gf-font-size-smaller">
                    <div>
                        <CopyableUIDComponent uid={formatInteger(id)} fontSize="inherit" />
                    </div>
                    {info || record ? (
                        <>
                            <div>
                                {i18.neurons.maturity}: {record ? formatNeuronMaturity(record) : '−'}
                            </div>
                            <Flex gap={4} align="center" wrap>
                                <NeuronStateIcon state={info?.state} />
                                <span>{getNeuronStateLabel(info?.state)}</span>
                                {delay ? <span>({delay.value === '0' ? delay.value : delay.type === 'remaining' ? i18.common.remainingDuration(delay.value) : delay.value})</span> : null}
                            </Flex>
                        </>
                    ) : (
                        <span>−</span>
                    )}
                    {props.actions ? null : details}
                </Flex>
            </Flex>
            {props.actions ? (
                <Flex align="center" wrap style={{columnGap: 24, rowGap: 8}}>
                    {props.actions}
                    {details}
                </Flex>
            ) : null}
        </Flex>
    );
};
