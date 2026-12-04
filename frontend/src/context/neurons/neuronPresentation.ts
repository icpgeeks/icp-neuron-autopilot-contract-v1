import {ICPToken, fromNullable} from '@dfinity/utils';
import {i18} from 'frontend/src/i18';
import {formatDurationSeconds} from 'frontend/src/utils/core/date/format';
import {formatTokenAmountWithSymbol} from 'frontend/src/utils/core/token/token';
import {NeuronState} from 'frontend/src/utils/ic/nns/governance.enums';
import type {NeuronInformation} from 'src/declarations/contract/contract.did';

const netStake = (neuron: NeuronInformation) => {
    const remaining = neuron.cached_neuron_stake_e8s - neuron.neuron_fees_e8s;
    return remaining < 0n ? 0n : remaining;
};
const totalMaturity = (neuron: NeuronInformation) => neuron.maturity_e8s_equivalent + (fromNullable(neuron.staked_maturity_e8s_equivalent) ?? 0n);

export const formatNeuronStake = (neuron?: NeuronInformation) => formatTokenAmountWithSymbol(neuron && netStake(neuron) + totalMaturity(neuron), ICPToken);
export const formatNeuronNetStake = (neuron: NeuronInformation) => formatTokenAmountWithSymbol(netStake(neuron), ICPToken);
export const formatNeuronMaturity = (neuron: NeuronInformation) => formatTokenAmountWithSymbol(totalMaturity(neuron), ICPToken);

export const getNeuronDissolveDelayFormatted = (state: number, seconds: bigint): {value: string; type: 'dissolveDelay' | 'remaining'} | undefined => {
    if (seconds < 0n) {
        return undefined;
    }
    const value = formatDurationSeconds(seconds) ?? i18.common.lessThanASecond;
    if (state === NeuronState.Dissolving) {
        return {value, type: 'remaining'};
    }
    if (state === NeuronState.Locked) {
        return {value, type: 'dissolveDelay'};
    }
};

export const neuronState = (neuron: NeuronInformation) => getNeuronStateLabel(fromNullable(neuron.info)?.state);

export const getNeuronStateLabel = (state: number | undefined) => {
    switch (state) {
        case NeuronState.Locked:
            return i18.neurons.locked;
        case NeuronState.Dissolving:
            return i18.neurons.dissolving;
        case NeuronState.Dissolved:
            return i18.neurons.dissolved;
        case NeuronState.Spawning:
            return i18.neurons.spawning;
        case undefined:
            return i18.common.unspecified;
        default:
            return i18.neurons.unknownState;
    }
};
