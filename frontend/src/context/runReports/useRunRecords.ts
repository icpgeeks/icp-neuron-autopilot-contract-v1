import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {DEFAULT_PAGINATION_CONFIG} from 'frontend/src/components/widgets/pagination/paginationUtils';
import {REPORT_PAGE_SIZE} from 'frontend/src/constants';
import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {i18} from 'frontend/src/i18';
import {toError} from 'frontend/src/utils/core/error/toError';
import {getDataAvailability, useFeature} from 'frontend/src/utils/core/feature/feature';
import {getPageStart} from 'frontend/src/utils/core/number/pagination';
import {requireSafeInteger} from 'frontend/src/utils/core/number/transform';
import {reusePromiseWrapper} from 'frontend/src/utils/core/promise/reusePromise';
import {useCallback, useMemo, useRef, useState} from 'react';
import type {ReportCollection, ReportPage} from 'src/declarations/contract/contract.did';
import {reportResponse} from './reportResponse';

type LoadedPage = {result: ReportPage; currentPage: number; total: number};

export const useRunRecords = (runId: bigint, collection: ReportCollection, pageSize = REPORT_PAGE_SIZE) => {
    const {logger} = useCanisterContext();
    const {call, invalidate: invalidateCall} = useICCanisterCallContract('getRunRecords');
    const [currentPage, setCurrentPage] = useState(1);
    const [page, setPage] = useState<LoadedPage>();
    const [feature, updateFeature] = useFeature();
    const generation = useRef(0);
    const invalidate = useCallback(() => {
        ++generation.current;
        invalidateCall();
    }, [invalidateCall]);
    const fetchRecords = useCallback(async () => {
        const request = ++generation.current;
        const start = getPageStart(currentPage, pageSize);
        updateFeature({status: {inProgress: true}});
        try {
            const response = await call([{run_id: runId, collection, start, count: BigInt(pageSize)}], {logger, logMessagePrefix: 'getRunRecords'});
            if (request !== generation.current) {
                return;
            }
            const result = reportResponse(response);
            const total = requireSafeInteger(result.total_count, i18.common.paginationRangeExceeded);
            setPage({result, total, currentPage});
            updateFeature({status: {inProgress: false, loaded: true}, error: {isError: false, error: undefined}});
        } catch (cause) {
            if (request !== generation.current) {
                return;
            }
            const error = toError(cause);
            logger.error('getRunRecords:', error);
            updateFeature({status: {inProgress: false, loaded: true}, error: {isError: true, error}});
        }
    }, [call, logger, runId, collection, currentPage, pageSize, updateFeature]);
    // eslint-disable-next-line react-hooks/refs -- reusePromiseWrapper stores the callback without invoking it during render.
    const refresh = useMemo(() => reusePromiseWrapper(fetchRecords), [fetchRecords]);
    const selectPage = useCallback(
        (currentPage: number) => {
            if (feature.status.inProgress) {
                return;
            }
            setCurrentPage(currentPage);
        },
        [feature.status.inProgress]
    );
    const state = useMemo(() => getDataAvailability(page?.result, feature), [page, feature]);
    const pagination = useMemo(
        () => ({
            ...DEFAULT_PAGINATION_CONFIG,
            pageSize,
            current: page?.currentPage ?? currentPage,
            total: page?.total,
            disabled: feature.status.inProgress,
            onChange: selectPage
        }),
        [page?.currentPage, page?.total, currentPage, pageSize, feature.status.inProgress, selectPage]
    );
    return useMemo(() => ({state, feature, pagination, refresh, invalidate, fetching: feature.status.inProgress, error: feature.error.error}), [state, feature, pagination, refresh, invalidate]);
};
