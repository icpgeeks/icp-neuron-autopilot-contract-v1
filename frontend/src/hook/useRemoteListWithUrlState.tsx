import {isNullish, nonNullish} from '@dfinity/utils';
import {DEFAULT_PAGE_SIZE} from 'frontend/src/constants';
import {getSerializedParamKey, useUrlState, type UrlStateOptions, type UrlStateResult} from 'frontend/src/hook/useUrlState';
import {toError} from 'frontend/src/utils/core/error/toError';
import {useFeature, type Feature} from 'frontend/src/utils/core/feature/feature';
import {extractValidPositiveInteger} from 'frontend/src/utils/core/number/transform';
import {reusePromiseWrapper} from 'frontend/src/utils/core/promise/reusePromise';
import type {Logger} from 'frontend/src/utils/logger/Logger';
import {useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState} from 'react';
import {caughtErrorMessage} from '../context/logger/loggerConstants';

const DEFAULT_CURRENT_PAGE = 1;
const MAX_PAGE_SIZE = 100;

type ListSortOrder = 'ascend' | 'descend';
type ListFilterValue = Array<string>;

/**
 * Types for table parameters
 */
type ListSortItem = {field: string; order: ListSortOrder};
export type ListState = {
    currentPage: number;
    pageSize: number;
    filters?: Record<string, ListFilterValue>;
    sort?: Array<ListSortItem>;
};

const defaultInitialState: ListState = {
    currentPage: DEFAULT_CURRENT_PAGE,
    pageSize: DEFAULT_PAGE_SIZE,
    filters: undefined,
    sort: undefined
};

/**
 * Hook options
 */
export interface RemoteListWithUrlStateOptions<ExtendedListState extends ListState = ListState> {
    initialState?: ExtendedListState;
    maxPageSize?: number;
    fixedPageSize?: boolean;
    queryParametersPrefix?: string;
    serializeStateForAdditionalProperties?: (state: Partial<ExtendedListState>, defaultState: ExtendedListState) => Record<string, any>;
    deserializeStateForAdditionalProperties?: (query: Record<string, any>, defaultState: ExtendedListState, prefix: string) => Record<string, any>;
}

/**
 * Result from the hook
 */
export interface RemoteListWithUrlStateResult<RemoteDataItemType, ExtendedListState extends ListState = ListState, Metadata = undefined> {
    listState: ExtendedListState;
    initialListState: ExtendedListState;
    displayedListState: ExtendedListState;
    updateListState: (newState: Partial<ExtendedListState>) => void;
    clearListState: UrlStateResult<ExtendedListState>['clearState'];

    feature: Feature;
    remoteData: Array<RemoteDataItemType> | undefined;
    listTotalSize: number | undefined;
    metadata: Metadata | undefined;

    fetchRemoteData: () => Promise<void>;
}

type RemotePage<RemoteDataItemType, Metadata> = {data: Array<RemoteDataItemType>; total: number; metadata?: Metadata};

export type RemoteDataProvider<RemoteDataItemType, ExtendedListState extends ListState = ListState, Metadata = undefined> = (
    params: ExtendedListState
) => Promise<RemotePage<RemoteDataItemType, Metadata> | undefined>;

/**
 * Hook implementation
 */
export const useRemoteListWithUrlState = <RemoteDataItemType, ExtendedListState extends ListState = ListState, Metadata = undefined>(
    remoteDataProvider: RemoteDataProvider<RemoteDataItemType, ExtendedListState, Metadata>,
    options: RemoteListWithUrlStateOptions<ExtendedListState> = {},
    logger: Logger,
    ctx: string = ''
): RemoteListWithUrlStateResult<RemoteDataItemType, ExtendedListState, Metadata> & {listState: ExtendedListState} => {
    const {initialState, queryParametersPrefix, serializeStateForAdditionalProperties, deserializeStateForAdditionalProperties, maxPageSize = MAX_PAGE_SIZE, fixedPageSize = false} = options;

    const targetInitialState: ExtendedListState = useMemo(() => initialState ?? (defaultInitialState as ExtendedListState), [initialState]);

    const urlStateOptions: UrlStateOptions = useMemo(() => {
        return {
            prefix: queryParametersPrefix
        };
    }, [queryParametersPrefix]);

    const serializeStateWithAdditionalProperties = useCallback(
        (state: Partial<ExtendedListState>, defaultState: ExtendedListState) => {
            return serializeState(state, defaultState, serializeStateForAdditionalProperties);
        },
        [serializeStateForAdditionalProperties]
    );

    const deserializeStateWithAdditionalProperties = useCallback(
        (query: Record<string, any>, defaultState: ExtendedListState, prefix: string) => {
            const state = deserializeState(query, defaultState, prefix, deserializeStateForAdditionalProperties, maxPageSize);
            return fixedPageSize ? {...state, pageSize: defaultState.pageSize} : state;
        },
        [deserializeStateForAdditionalProperties, fixedPageSize, maxPageSize]
    );

    const {
        state: listState,
        updateState: updateListState,
        replaceState: replaceListState,
        clearState: clearListState
    } = useUrlState<ExtendedListState>(targetInitialState, serializeStateWithAdditionalProperties, deserializeStateWithAdditionalProperties, urlStateOptions);

    const [remotePage, setRemotePage] = useState<RemotePage<RemoteDataItemType, Metadata>>();
    const [loadedListState, setLoadedListState] = useState<ExtendedListState>();
    const [feature, updateFeature] = useFeature();
    const generation = useRef(0);
    const invalidate = useCallback(() => {
        ++generation.current;
    }, []);

    const loadRemoteData = useCallback(async () => {
        const request = ++generation.current;
        try {
            updateFeature({status: {inProgress: true}});
            const result = await remoteDataProvider(listState);
            if (request !== generation.current) {
                return;
            }
            if (result) {
                const lastPage = Math.max(DEFAULT_CURRENT_PAGE, Math.ceil(result.total / listState.pageSize));
                if (listState.currentPage > lastPage) {
                    replaceListState({...listState, currentPage: lastPage});
                    return;
                }
            }
            setRemotePage(result);
            setLoadedListState(listState);
            updateFeature({
                status: {inProgress: false, loaded: true},
                error: {isError: false, error: undefined}
            });
        } catch (e) {
            if (request !== generation.current) {
                return;
            }
            logger.error(caughtErrorMessage(`useRemoteListWithUrlState.fetchRemoteData[${ctx}]:`), e);
            updateFeature({
                status: {inProgress: false, loaded: true},
                error: {isError: true, error: toError(e)}
            });
        }
    }, [updateFeature, remoteDataProvider, listState, replaceListState, logger, ctx]);
    // eslint-disable-next-line react-hooks/refs -- reusePromiseWrapper stores the callback without invoking it during render.
    const fetchRemoteData = useMemo(() => reusePromiseWrapper(loadRemoteData), [loadRemoteData]);

    // A previous URL must not replace the current one before passive effects run.
    useLayoutEffect(() => invalidate, [fetchRemoteData, invalidate]);
    useEffect(() => {
        void fetchRemoteData();
    }, [fetchRemoteData]);

    return useMemo(
        () => ({
            listState,
            displayedListState: loadedListState ?? listState,
            initialListState: targetInitialState,
            updateListState,
            clearListState,
            feature,
            remoteData: remotePage?.data,
            listTotalSize: remotePage?.total,
            metadata: remotePage?.metadata,
            fetchRemoteData
        }),
        [listState, loadedListState, targetInitialState, updateListState, clearListState, feature, remotePage, fetchRemoteData]
    );
};

const escape = encodeURIComponent;

const decodeListValue = (value: string): string | undefined => {
    try {
        return decodeURIComponent(value);
    } catch (error) {
        if (error instanceof URIError) {
            return undefined;
        }
        throw error;
    }
};

const serializeState = <ExtendedListState extends ListState = ListState>(
    state: Partial<ExtendedListState>,
    defaultState: ExtendedListState,
    serializeStateForAdditionalProperties?: (state: Partial<ExtendedListState>, defaultState: ExtendedListState) => Record<string, any>
): Record<string, any> => {
    const sort = state.sort?.length && JSON.stringify(state.sort) !== JSON.stringify(defaultState.sort) ? state.sort.map((s) => serializeListSortItem(s)).join(',') : undefined;

    let filters: string | undefined;
    if (state.filters) {
        const hasFilters = Object.keys(state.filters).length > 0;
        if (hasFilters) {
            const normalizedStateFilters = normalizeFilters(state.filters);
            const normalizedDefaultFilters = normalizeFilters(defaultState.filters);
            const isDifferentFromDefault = JSON.stringify(normalizedStateFilters) !== JSON.stringify(normalizedDefaultFilters);
            if (isDifferentFromDefault) {
                filters = Object.entries(state.filters)
                    .map(([key, values]) => serializeListFilterItem(key, values))
                    .join(';');
            }
        }
    }

    const currentPage = state.currentPage != undefined && state.currentPage !== defaultState.currentPage ? state.currentPage : undefined;

    const pageSize = state.pageSize != undefined && state.pageSize !== defaultState.pageSize && state.pageSize <= MAX_PAGE_SIZE ? state.pageSize : undefined;

    const additionalProperties = serializeStateForAdditionalProperties ? serializeStateForAdditionalProperties(state, defaultState) : {};

    return {
        ...additionalProperties,
        ...{sort},
        ...{filters},
        ...{currentPage},
        ...{pageSize}
    };
};

const serializeListSortItem = (item: ListSortItem): string => {
    return item.order == 'descend' ? `-${item.field}` : item.field;
};

const serializeListFilterItem = (key: string, values: Array<string>) => `${escape(key)}:${values.map(escape).join(',')}`;

const deserializeState = <ExtendedListState extends ListState = ListState>(
    query: Record<string, any>,
    defaultState: ExtendedListState,
    prefix: string,
    deserializeStateForAdditionalProperties?: (query: Record<string, any>, defaultState: ExtendedListState, prefix: string) => Record<string, any>,
    maxPageSize: number = MAX_PAGE_SIZE
): ExtendedListState => {
    const sortValue = query[getSerializedParamKey('sort', prefix)];
    const sort: Array<ListSortItem> | undefined = deserializeListSortItem(sortValue, defaultState.sort);

    const filtersValue = query[getSerializedParamKey('filters', prefix)];
    const parsedFilters =
        typeof filtersValue === 'string'
            ? filtersValue.split(';').reduce(
                  (acc, pair) => {
                      const deserializedPair = deserializeListFilterItem(pair);
                      if (nonNullish(deserializedPair)) {
                          acc[deserializedPair.key] = deserializedPair.values;
                      }
                      return acc;
                  },
                  {} as Record<string, Array<string>>
              )
            : undefined;
    const filters = parsedFilters && Object.keys(parsedFilters).length ? parsedFilters : defaultState.filters;
    const currentPageValue = query[getSerializedParamKey('currentPage', prefix)];
    const currentPage = Math.max(1, extractValidPositiveInteger(currentPageValue) ?? defaultState.currentPage);
    const pageSizeValue = query[getSerializedParamKey('pageSize', prefix)];
    let pageSize = Math.max(1, extractValidPositiveInteger(pageSizeValue) ?? defaultState.pageSize);
    if (pageSize > maxPageSize) {
        pageSize = defaultState.pageSize;
    }

    const additionalProperties = deserializeStateForAdditionalProperties ? deserializeStateForAdditionalProperties(query, defaultState, prefix) : {};
    return {
        ...additionalProperties,
        sort: sort,
        filters: filters,
        currentPage,
        pageSize
    } as ExtendedListState;
};

const deserializeListSortItem = (sortValue: unknown, defaultSortItems?: Array<ListSortItem>): Array<ListSortItem> | undefined => {
    const items: Array<ListSortItem> = [];
    if (typeof sortValue === 'string') {
        for (const item of sortValue.split(',')) {
            const descending = item.startsWith('-');
            const field = decodeListValue(descending ? item.slice(1) : item);
            if (field) {
                items.push({field, order: descending ? 'descend' : 'ascend'});
            }
        }
    }
    return items.length ? items : defaultSortItems;
};

const deserializeListFilterItem = (filterValue: string): {key: string; values: Array<string>} | undefined => {
    const [rawKey, rawValues] = filterValue.split(':');
    if (!rawKey || !rawValues) {
        return undefined;
    }
    const key = decodeListValue(rawKey);
    if (!key) {
        return undefined;
    }
    const values = rawValues.split(',').map(decodeListValue).filter(nonNullish);
    return values.length ? {key, values} : undefined;
};

/**
 * Normalizes the provided filters by removing entries with empty values and returning only those
 * with non-empty values. If the input is undefined or all entries are empty, the function returns undefined.
 *
 * @param {Record<string, ListFilterValue>} [filters] - The filters to normalize, represented as a record
 * where the key is a string and the value is of type ListFilterValue.
 * @returns {Record<string, ListFilterValue> | undefined} - The normalized filters excluding entries
 * with empty values, or undefined if no valid filters exist.
 */
const normalizeFilters = (filters?: Record<string, ListFilterValue>): Record<string, ListFilterValue> | undefined => {
    if (isNullish(filters)) {
        return undefined;
    }

    const normalizedFilters: Record<string, ListFilterValue> = {};
    Object.entries(filters).forEach(([key, value]) => {
        if (value.length > 0) {
            normalizedFilters[key] = value;
        }
    });

    return Object.keys(normalizedFilters).length > 0 ? normalizedFilters : undefined;
};
