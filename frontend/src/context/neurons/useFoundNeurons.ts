import {fromNullable} from '@dfinity/utils';
import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {useStorageContext} from 'frontend/src/context/storage/StorageProvider';
import {i18} from 'frontend/src/i18';
import {toError} from 'frontend/src/utils/core/error/toError';
import {useFeature} from 'frontend/src/utils/core/feature/feature';
import {useCallback, useLayoutEffect, useMemo, useRef, useState} from 'react';
import type {NeuronInformation, NeuronPageCursor} from 'src/declarations/contract/contract.did';
import {useNeuronListCommand} from './useNeuronListCommand';

type FoundResult = {neurons: Array<NeuronInformation>; selectionVersion: bigint; request: number};

export const useFoundNeurons = () => {
    const {logger} = useCanisterContext();
    const {selectionCommand} = useStorageContext();
    const {waitForPending} = selectionCommand;
    const {call} = useICCanisterCallContract('findNeurons');
    const [result, setResult] = useState<FoundResult>();
    const [feature, updateFeature] = useFeature();
    const generation = useRef(0);
    const refresh = useCallback(async () => {
        const request = ++generation.current;
        updateFeature({status: {inProgress: true}});
        try {
            await waitForPending();
            const neurons = new Map<bigint, NeuronInformation>();
            let selectionVersion: bigint | undefined;
            let cursor: NeuronPageCursor | undefined;
            while (generation.current === request) {
                const response = await call([{cursor: cursor === undefined ? [] : [cursor], selection_version: selectionVersion === undefined ? [] : [selectionVersion]}], {
                    logger,
                    logMessagePrefix: 'findNeurons'
                });
                if (generation.current !== request) {
                    return;
                }
                if ('Err' in response && 'StaleSelectionVersion' in response.Err) {
                    throw new Error(i18.neurons.searchSelectionChanged);
                }
                if (!('Ok' in response)) {
                    throw new Error(i18.common.error.unableTo);
                }
                const page = response.Ok;
                if (selectionVersion !== undefined && selectionVersion !== page.selection_version) {
                    throw new Error(i18.neurons.searchSelectionChanged);
                }
                selectionVersion = page.selection_version;
                for (const neuron of page.neurons) {
                    neurons.set(neuron.id, neuron);
                }
                // An empty filtered page can still have a continuation in the original Governance result.
                const next = fromNullable(page.next_cursor);
                if (next === undefined) {
                    setResult({neurons: Array.from(neurons.values()), selectionVersion: page.selection_version, request});
                    updateFeature({error: {isError: false, error: undefined}});
                    return;
                }
                const offset = cursor === undefined ? 0n : cursor.page_number * cursor.page_size;
                // Retrying an oversized page at a smaller size can overlap an earlier
                // page. The smaller cursor still advances the scan at its new size.
                const reduced = cursor !== undefined && next.page_size < cursor.page_size;
                if (next.page_size === 0n || (!reduced && next.page_number * next.page_size <= offset)) {
                    throw new Error(i18.common.error.unableTo);
                }
                cursor = next;
            }
        } catch (cause) {
            if (generation.current === request) {
                setResult(undefined);
                updateFeature({error: {isError: true, error: toError(cause)}});
            }
        } finally {
            if (generation.current === request) {
                updateFeature({status: {inProgress: false, loaded: true}});
            }
        }
    }, [waitForPending, call, logger, updateFeature]);
    const invalidate = useCallback(() => {
        ++generation.current;
    }, []);
    useLayoutEffect(() => {
        void refresh();
        return invalidate;
    }, [refresh, invalidate]);
    const fetching = !feature.status.loaded || feature.status.inProgress;
    const {commandBusy, submit, submitAll} = useNeuronListCommand(generation, result?.selectionVersion, fetching, refresh);
    return useMemo(() => ({result, fetching, error: feature.error.error, refresh, commandBusy, submit, submitAll}), [result, fetching, feature.error.error, refresh, commandBusy, submit, submitAll]);
};
