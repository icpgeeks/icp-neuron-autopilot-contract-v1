import {fromNullable, nonNullish} from '@dfinity/utils';
import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import type {useStorage} from 'frontend/src/context/storage/useStorage';
import type {KeysOfUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useCallback, useMemo, useRef} from 'react';
import type {BulkNeuronSelectionError, ChangeNeuronSelectionError, GetStorageInformationResult, NeuronSelectionAction} from 'src/declarations/contract/contract.did';

export type SelectionAction = KeysOfUnion<NeuronSelectionAction>;
export type BulkSelectionAction = {type: 'ConnectAll'; neuronIds: Array<bigint>} | {type: 'DisconnectAll' | 'UnblockAll'};
export type SelectionResult = {type: 'applied'} | {type: 'failed'} | {type: 'tooManyNeurons'; count: bigint; limit: bigint};

type SelectionResponse = {Ok: GetStorageInformationResult} | {Err: ChangeNeuronSelectionError | BulkNeuronSelectionError} | {Thrown: Error};

type SelectionStorage = Pick<ReturnType<typeof useStorage>, 'state' | 'commandInProgress' | 'setCommandInProgress' | 'applyStorageInformation' | 'refreshAfterCommand'>;

export const useNeuronSelectionCommand = (storage: SelectionStorage) => {
    const {state, commandInProgress, setCommandInProgress, applyStorageInformation, refreshAfterCommand} = storage;
    const {logger} = useCanisterContext();
    const {call: connect} = useICCanisterCallContract('connectNeuron');
    const {call: block} = useICCanisterCallContract('blockNeuron');
    const {call: disconnect} = useICCanisterCallContract('disconnectNeuron');
    const {call: unblock} = useICCanisterCallContract('unblockNeuron');
    const {call: connectAll} = useICCanisterCallContract('connectAll');
    const {call: disconnectAll} = useICCanisterCallContract('disconnectAll');
    const {call: unblockAll} = useICCanisterCallContract('unblockAll');
    const pending = useRef<Promise<SelectionResult>>();
    const waitForPending = useCallback(() => pending.current, []);
    const execute = useCallback(
        (send: () => Promise<SelectionResponse>): Promise<SelectionResult> => {
            if (pending.current || commandInProgress || state.type !== 'available' || state.data.type !== 'Owner' || nonNullish(fromNullable(state.data.state.state.run))) {
                return Promise.resolve({type: 'failed'});
            }
            setCommandInProgress(true);
            pending.current = (async (): Promise<SelectionResult> => {
                try {
                    const response = await send();
                    if ('Ok' in response) {
                        applyStorageInformation(response.Ok.storage_information);
                        return {type: 'applied'};
                    }
                    if ('Err' in response && 'TooManyNeurons' in response.Err) {
                        return {type: 'tooManyNeurons', ...response.Err.TooManyNeurons};
                    }
                    // A read started before the command cannot resolve a lost reply or a version conflict.
                    await refreshAfterCommand();
                    return {type: 'failed'};
                } finally {
                    pending.current = undefined;
                    setCommandInProgress(false);
                }
            })();
            return pending.current;
        },
        [applyStorageInformation, commandInProgress, refreshAfterCommand, setCommandInProgress, state]
    );
    const submit = useCallback(
        (action: SelectionAction, id: bigint, selectionVersion: bigint) => {
            const call = {Connect: connect, Block: block, Disconnect: disconnect, Unblock: unblock}[action];
            return execute(() => call([{neuron_id: id, selection_version: selectionVersion}], {logger, logMessagePrefix: action}));
        },
        [block, connect, disconnect, execute, logger, unblock]
    );
    const submitAll = useCallback(
        (action: BulkSelectionAction, selectionVersion: bigint) => {
            const options = {logger, logMessagePrefix: action.type};
            if (action.type === 'ConnectAll') {
                return execute(() =>
                    connectAll([{neuron_ids: BigUint64Array.from(action.neuronIds), selection_version: selectionVersion}], {
                        ...options,
                        argsToLog: [{count: action.neuronIds.length, selectionVersion}]
                    })
                );
            }
            const call = action.type === 'DisconnectAll' ? disconnectAll : unblockAll;
            return execute(() => call([{selection_version: selectionVersion}], options));
        },
        [connectAll, disconnectAll, execute, logger, unblockAll]
    );
    return useMemo(() => ({submit, submitAll, waitForPending}), [submit, submitAll, waitForPending]);
};
