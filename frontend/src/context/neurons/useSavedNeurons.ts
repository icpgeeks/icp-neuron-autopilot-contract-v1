import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {SAVED_NEURONS_PAGE_SIZE} from 'frontend/src/constants';
import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {useStorageContext} from 'frontend/src/context/storage/StorageProvider';
import {i18} from 'frontend/src/i18';
import {toError} from 'frontend/src/utils/core/error/toError';
import {useFeature} from 'frontend/src/utils/core/feature/feature';
import {getPageStart} from 'frontend/src/utils/core/number/pagination';
import {requireSafeInteger} from 'frontend/src/utils/core/number/transform';
import {useCallback, useLayoutEffect, useMemo, useRef, useState} from 'react';
import {savedNeuronRow, type SavedNeuronRow} from './savedNeuronRow';
import {useNeuronListCommand} from './useNeuronListCommand';

export type {SavedNeuronRow} from './savedNeuronRow';
export type SavedNeuronList = 'Connected' | 'Blocked';
type SavedPage = {current: number; total: number; selectionVersion: bigint; rows: Array<SavedNeuronRow>};

export const useSavedNeurons = (list: SavedNeuronList) => {
    const {logger} = useCanisterContext();
    const {selectionCommand} = useStorageContext();
    const {waitForPending} = selectionCommand;
    const {call: readIds} = useICCanisterCallContract('getNeuronIds');
    const {call: readProperties} = useICCanisterCallContract('getNeuronProperties');
    const [page, setPage] = useState<SavedPage>();
    const [feature, updateFeature] = useFeature();
    const generation = useRef(0);
    const requestedPage = useRef(1);
    const readRows = useCallback(
        async (ids: Array<bigint>, version: bigint): Promise<Array<SavedNeuronRow> | 'stale'> => {
            if (!ids.length) {
                return [];
            }
            const response = await readProperties([{neuron_ids: BigUint64Array.from(ids), selection_version: version}], {logger, logMessagePrefix: 'getNeuronProperties'});
            if ('Ok' in response) {
                const byId = new Map(response.Ok.map(({neuron_id, properties}) => [neuron_id, properties] as const));
                return ids.map((id) => savedNeuronRow(id, byId.get(id)));
            }
            if ('Err' in response && 'StaleSelectionVersion' in response.Err) {
                return 'stale';
            }
            return ids.map((id) => ({id, type: 'readFailed'}));
        },
        [readProperties, logger]
    );
    const load = useCallback(
        async (current: number, retryPage?: SavedPage) => {
            const request = ++generation.current;
            requestedPage.current = current;
            updateFeature({status: {inProgress: true}});
            try {
                // Reopening a list while a command is pending must read its committed selection.
                await waitForPending();
                if (request !== generation.current) {
                    return;
                }
                if (retryPage) {
                    const ids = retryPage.rows.filter((row) => row.type === 'readFailed').map((row) => row.id);
                    const rows = await readRows(ids, retryPage.selectionVersion);
                    if (request !== generation.current) {
                        return;
                    }
                    if (rows !== 'stale') {
                        const byId = new Map(rows.map((row) => [row.id, row]));
                        setPage({...retryPage, rows: retryPage.rows.map((row) => byId.get(row.id) ?? row)});
                        return;
                    }
                }
                // A concurrent edit may change the last page or invalidate the IDs during the NNS read.
                while (request === generation.current) {
                    const response = await readIds([{list: list === 'Connected' ? {Connected: null} : {Blocked: null}, start: getPageStart(current, SAVED_NEURONS_PAGE_SIZE)}], {
                        logger,
                        logMessagePrefix: 'getNeuronIds'
                    });
                    if (request !== generation.current) {
                        return;
                    }
                    if ('Thrown' in response) {
                        throw response.Thrown;
                    }
                    if ('Err' in response) {
                        throw new Error('NotOwner' in response.Err ? i18.neurons.onlyTheOwnerCanReadNeurons : i18.common.error.notActivatedShort);
                    }
                    const {neuron_ids, total_count, selection_version} = response.Ok;
                    const total = requireSafeInteger(total_count, i18.common.paginationRangeExceeded);
                    const last = Math.max(1, Math.ceil(total / SAVED_NEURONS_PAGE_SIZE));
                    if (current > last) {
                        current = last;
                        requestedPage.current = current;
                        if (total > 0) {
                            continue;
                        }
                    }
                    const rows = await readRows(Array.from(neuron_ids), selection_version);
                    if (request !== generation.current) {
                        return;
                    }
                    if (rows !== 'stale') {
                        setPage({current, rows, total, selectionVersion: selection_version});
                        updateFeature({error: {isError: false, error: undefined}});
                        return;
                    }
                }
            } catch (cause) {
                if (request === generation.current) {
                    setPage(undefined);
                    updateFeature({error: {isError: true, error: toError(cause)}});
                }
            } finally {
                if (request === generation.current) {
                    updateFeature({status: {inProgress: false, loaded: true}});
                }
            }
        },
        [list, logger, readIds, readRows, updateFeature, waitForPending]
    );
    const invalidate = useCallback(() => {
        ++generation.current;
    }, []);
    useLayoutEffect(() => {
        void load(1);
        return invalidate;
    }, [load, invalidate]);
    const refresh = useCallback(() => load(requestedPage.current), [load]);
    const selectPage = useCallback((current: number) => load(current), [load]);
    const retryRows = useCallback(async () => {
        if (page) {
            await load(page.current, page);
        }
    }, [page, load]);
    const {commandBusy, submit, submitAll} = useNeuronListCommand(generation, page?.selectionVersion, feature.status.inProgress, refresh);
    return useMemo(
        () => ({
            page,
            fetching: !feature.status.loaded || feature.status.inProgress,
            error: feature.error.error,
            commandBusy,
            refresh,
            retryRows,
            selectPage,
            submit,
            submitAll
        }),
        [page, feature, commandBusy, refresh, retryRows, selectPage, submit, submitAll]
    );
};
