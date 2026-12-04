import {fromNullable} from '@dfinity/utils';
import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {i18} from 'frontend/src/i18';
import {getPageStart} from 'frontend/src/utils/core/number/pagination';
import {requireSafeInteger} from 'frontend/src/utils/core/number/transform';
import type {KeysOfUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useCallback, useMemo} from 'react';
import type {RunHistoryFilter} from 'src/declarations/contract/contract.did';
import {DEFAULT_PAGINATION_CONFIG} from '../../components/widgets/pagination/paginationUtils';
import {HISTORY_PAGE_SIZE} from '../../constants';
import {useRemoteListWithUrlState, type ListState} from '../../hook/useRemoteListWithUrlState';
import {getSerializedParamKey} from '../../hook/useUrlState';
import {useCanisterContext} from '../canister/CanisterProvider';
import {reportResponse} from './reportResponse';

export type HistoryFilter = KeysOfUnion<RunHistoryFilter>;
type HistoryListState = ListState & {outcome: HistoryFilter};

const initialState: HistoryListState = {currentPage: 1, pageSize: HISTORY_PAGE_SIZE, outcome: 'All'};
const listOptions = {
    initialState,
    queryParametersPrefix: 'runHistory.',
    maxPageSize: HISTORY_PAGE_SIZE,
    serializeStateForAdditionalProperties: ({outcome}: Partial<HistoryListState>) => ({
        outcome: outcome === 'All' ? undefined : outcome?.toLowerCase()
    }),
    deserializeStateForAdditionalProperties: (query: Record<string, unknown>, defaultState: HistoryListState, prefix: string) => {
        switch (query[getSerializedParamKey('outcome', prefix)]) {
            case 'completed':
                return {outcome: 'Completed'};
            case 'partial':
                return {outcome: 'Partial'};
            case 'failed':
                return {outcome: 'Failed'};
            default:
                return {outcome: defaultState.outcome};
        }
    }
};

const apiFilters = {
    All: {All: null},
    Completed: {Completed: null},
    Partial: {Partial: null},
    Failed: {Failed: null}
} satisfies {[K in HistoryFilter]: Extract<RunHistoryFilter, Record<K, null>>};

export const useRunHistory = () => {
    const {logger} = useCanisterContext();
    const {call} = useICCanisterCallContract('getRunHistory');
    const load = useCallback(
        async ({currentPage, pageSize, outcome}: HistoryListState) => {
            const start = getPageStart(currentPage, pageSize);
            const result = reportResponse(await call([{start, count: BigInt(pageSize), filter: apiFilters[outcome]}], {logger, logMessagePrefix: 'getRunHistory'}));
            return {
                data: result.runs,
                total: requireSafeInteger(result.total_count, i18.history.historySizeExceedsBrowserPaginationRange),
                metadata: fromNullable(result.retention_limit)
            };
        },
        [call, logger]
    );
    const list = useRemoteListWithUrlState(load, listOptions, logger, 'RunHistoryProvider');
    return useMemo(
        () => ({
            ...list,
            retentionLimit: list.metadata,
            filter: list.listState.outcome,
            selectFilter: (outcome: HistoryFilter) => list.updateListState({currentPage: 1, outcome}),
            pagination: {
                ...DEFAULT_PAGINATION_CONFIG,
                current: list.displayedListState.currentPage,
                pageSize: list.displayedListState.pageSize,
                total: list.listTotalSize,
                disabled: list.feature.status.inProgress,
                onChange: (currentPage: number, pageSize: number) => list.updateListState({currentPage, pageSize})
            }
        }),
        [list]
    );
};
