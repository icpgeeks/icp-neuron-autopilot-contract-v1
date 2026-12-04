import {fromNullable} from '@dfinity/utils';
import type {NeuronInfo, NeuronInformation, NeuronProperties} from 'src/declarations/contract/contract.did';

export type SavedNeuronRow =
    | {type: 'available'; id: bigint; neuron: NeuronInformation}
    | {type: 'noDirectAccess'; id: bigint; neuron?: NeuronInformation; info?: NeuronInfo}
    | {type: 'readFailed'; id: bigint};

export function savedNeuronRow(id: bigint, properties?: NeuronProperties): SavedNeuronRow {
    if (!properties) {
        return {id, type: 'readFailed'};
    }
    if ('Available' in properties) {
        return {id, type: 'available', neuron: properties.Available};
    }
    if ('NoDirectAccess' in properties) {
        const neuron = fromNullable(properties.NoDirectAccess.neuron);
        const info = fromNullable(properties.NoDirectAccess.info) ?? (neuron && fromNullable(neuron.info));
        return {id, type: 'noDirectAccess', neuron, info};
    }
    return {id, type: 'readFailed'};
}
