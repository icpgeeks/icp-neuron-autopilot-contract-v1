import {fromNullable, ICPToken, isNullish, nonNullish, uint8ArrayToHexString} from '@dfinity/utils';
import {Flex, Modal} from 'antd';
import {TimestampComponent} from 'frontend/src/components/widgets/TimestampComponent';
import {formatNeuronStake, getNeuronDissolveDelayFormatted, neuronState} from 'frontend/src/context/neurons/neuronPresentation';
import {i18} from 'frontend/src/i18';
import {formatBoolean} from 'frontend/src/utils/core/boolean/format';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {formatTokenAmountWithSymbol} from 'frontend/src/utils/core/token/token';
import {useState, type ReactNode} from 'react';
import type {NeuronInformation} from 'src/declarations/contract/contract.did';
import {formatDateAgo, formatDurationSeconds} from '../../../../utils/core/date/format';
import {formatAtomicAmountRounded} from '../../../../utils/core/number/atomic/atomic';
import {NeuronState, NeuronType, NeuronVisibility} from '../../../../utils/ic/nns/governance.enums';
import {KeyValueRow} from '../../../widgets/KeyValueRow';
import {ModalTitle} from '../../../widgets/ModalTitle';
import {DefaultButton} from '../../../widgets/button/DefaultButton';
import {LinkButton} from '../../../widgets/button/LinkButton';
import {DEFAULT_MODAL_PROPS, MODAL_CONTENT_GAP} from '../../../widgets/modalUtils';
import {CopyableUIDComponent} from '../../../widgets/uid/CopyableUIDComponent';

export const NeuronInfoModalRenderer = ({record}: {record: NeuronInformation}) => {
    const [open, setOpen] = useState(false);
    return (
        <>
            <div>
                <LinkButton className="gf-underline gf-no-padding gf-font-size-smaller" onClick={() => setOpen(true)}>
                    {i18.neurons.viewDetails}
                </LinkButton>
            </div>
            <Modal
                {...DEFAULT_MODAL_PROPS}
                open={open}
                centered
                closable
                onCancel={() => setOpen(false)}
                footer={
                    <DefaultButton block onClick={() => setOpen(false)}>
                        {i18.common.button.closeButton}
                    </DefaultButton>
                }>
                <NeuronDetails record={record} />
            </Modal>
        </>
    );
};

const Row = ({label, value, vertical = false, noWrap = false}: {label: string; value: ReactNode; vertical?: boolean; noWrap?: boolean}) => (
    <KeyValueRow
        gap={vertical ? 0 : 8}
        vertical={vertical}
        justify="space-between"
        label={label}
        value={value}
        valueClassName={`${vertical ? 'gf-ta-left' : 'gf-ta-right'} ${noWrap ? 'gf-noWrap' : 'gf-breakWord'}`}
    />
);

const NeuronDetails = ({record}: {record: NeuronInformation}) => {
    const info = fromNullable(record.info);
    const bonusBase = fromNullable(record.eight_year_gang_bonus_base_e8s);
    const neuronType = fromNullable(record.neuron_type);
    const visibility = fromNullable(record.visibility);
    const controller = fromNullable(record.controller);
    const dissolveDelay = nonNullish(info) ? getNeuronDissolveDelayFormatted(info.state, info.dissolve_delay_seconds) : undefined;
    const age = nonNullish(info)
        ? info.state === NeuronState.Locked
            ? (formatDurationSeconds(info.age_seconds, {showMillis: true}) ?? i18.common.unspecified)
            : i18.common.notApplicable
        : i18.common.unspecified;
    return (
        <Flex vertical gap={MODAL_CONTENT_GAP}>
            <div>
                <ModalTitle>{i18.neurons.title(formatInteger(record.id))}</ModalTitle>
                <div className="gf-ant-color-secondary gf-font-size-smaller">{i18.neurons.lastUpdated(formatDateAgo(record.fetched_at))}</div>
            </div>
            <Flex vertical gap={24}>
                <Flex vertical gap={8}>
                    <Row label={i18.common.createdUtc} value={<TimestampComponent value={record.created_timestamp_seconds} unit="seconds" utcSuffix={false} fallback={i18.common.unspecified} />} />
                    <Row noWrap label={i18.neurons.state} value={neuronState(record)} />
                    <Row
                        noWrap
                        label={dissolveDelay?.type === 'remaining' ? i18.neurons.remainingLabel : i18.neurons.dissolveDelay}
                        value={dissolveDelay?.value ?? (nonNullish(info) ? i18.common.notApplicable : i18.common.unspecified)}
                    />
                    <Row noWrap label={i18.neurons.age} value={age} />
                    <Row
                        label={i18.neurons.agingSinceUtc}
                        value={
                            isNullish(info) ? (
                                i18.common.unspecified
                            ) : info.state === NeuronState.Locked ? (
                                <TimestampComponent value={record.aging_since_timestamp_seconds} unit="seconds" utcSuffix={false} fallback={i18.common.unspecified} />
                            ) : (
                                i18.common.notApplicable
                            )
                        }
                    />
                </Flex>
                <Flex vertical gap={8}>
                    <Row noWrap label={i18.neurons.totalStake} value={formatNeuronStake(record)} />
                    <Row noWrap label={i18.neurons.cachedNeuronStake} value={formatTokenAmountWithSymbol(record.cached_neuron_stake_e8s, ICPToken)} />
                    <Row noWrap label={i18.neurons.stakedMaturity} value={formatTokenAmountWithSymbol(fromNullable(record.staked_maturity_e8s_equivalent) ?? 0n, ICPToken)} />
                    <Row noWrap label={i18.neurons.maturity} value={formatTokenAmountWithSymbol(record.maturity_e8s_equivalent, ICPToken)} />
                    <Row noWrap label={i18.neurons.neuronFees} value={formatTokenAmountWithSymbol(record.neuron_fees_e8s, ICPToken)} />
                    <Row noWrap label={i18.neurons.autoStakeMaturity} value={formatBoolean(fromNullable(record.auto_stake_maturity))} />
                    <Row noWrap label={i18.neurons.eightYearBonusBase} value={isNullish(bonusBase) ? i18.common.unspecified : formatTokenAmountWithSymbol(bonusBase, ICPToken)} />
                </Flex>
                <Flex vertical gap={8}>
                    <Row noWrap label={i18.neurons.potentialVotingPower} value={formatAtomicAmountRounded(fromNullable(record.potential_voting_power)) ?? i18.common.unspecified} />
                    <Row noWrap label={i18.neurons.decidingVotingPower} value={formatAtomicAmountRounded(fromNullable(record.deciding_voting_power)) ?? i18.common.unspecified} />
                    <Row
                        label={i18.neurons.votingPowerRefreshedUtc}
                        value={<TimestampComponent value={fromNullable(record.voting_power_refreshed_timestamp_seconds)} unit="seconds" utcSuffix={false} fallback={i18.common.unspecified} />}
                    />
                </Flex>
                <Flex vertical gap={8}>
                    <Row noWrap label={i18.neurons.neuronType} value={neuronType === NeuronType.Seed ? i18.neurons.seed : neuronType === NeuronType.Ect ? i18.neurons.ect : i18.common.unspecified} />
                    <Row noWrap label={i18.neurons.kycVerified} value={formatBoolean(record.kyc_verified)} />
                    <Row noWrap label={i18.neurons.notForProfit} value={formatBoolean(record.not_for_profit)} />
                    <Row label={i18.neurons.knownNeuronName} value={fromNullable(record.known_neuron_name) ?? i18.common.unspecified} />
                    <Row
                        label={i18.neurons.joinedCommunityFundUtc}
                        value={<TimestampComponent value={fromNullable(record.joined_community_fund_timestamp_seconds)} unit="seconds" utcSuffix={false} fallback={i18.common.unspecified} />}
                    />
                    <Row
                        noWrap
                        label={i18.neurons.visibility}
                        value={visibility === NeuronVisibility.Private ? i18.neurons.private : visibility === NeuronVisibility.Public ? i18.status.public : i18.common.unspecified}
                    />
                </Flex>
                <Flex vertical gap={8}>
                    <Row label={i18.common.neuronId} vertical value={<CopyableUIDComponent uid={formatInteger(record.id)} />} />
                    <Row label={i18.common.controller} vertical value={nonNullish(controller) ? <CopyableUIDComponent uid={controller.toText()} /> : i18.common.unspecified} />
                    <Row
                        label={i18.neurons.hotkeys}
                        vertical
                        value={record.hot_keys.map((p) => (
                            <div key={p.toText()}>
                                <CopyableUIDComponent uid={p.toText()} />
                            </div>
                        ))}
                    />
                    <Row label={i18.neurons.subaccount} vertical value={<CopyableUIDComponent uid={uint8ArrayToHexString(record.account)} />} />
                </Flex>
            </Flex>
        </Flex>
    );
};
