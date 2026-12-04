import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {i18} from 'frontend/src/i18';
import {getPageStart} from 'frontend/src/utils/core/number/pagination';
import {requireSafeInteger} from 'frontend/src/utils/core/number/transform';
import {useCallback, useMemo} from 'react';
import {DEFAULT_PAGINATION_CONFIG} from '../../components/widgets/pagination/paginationUtils';
import {EVENTS_PAGE_SIZE} from '../../constants';
import {useRemoteListWithUrlState, type ListState} from '../../hook/useRemoteListWithUrlState';
import {getSingleEntryUnion} from '../../utils/core/typescript/typescriptAddons';
import {useCanisterContext} from '../canister/CanisterProvider';

const initialState: ListState = {currentPage: 1, pageSize: EVENTS_PAGE_SIZE};
const listOptions = {initialState, fixedPageSize: true, queryParametersPrefix: 'contractEvents.'};

export const useContractEvents = () => {
    const {logger} = useCanisterContext();
    const {call} = useICCanisterCallContract('getStorageEvents');
    const load = useCallback(
        async ({currentPage}: ListState) => {
            const response = await call([{start: getPageStart(currentPage, EVENTS_PAGE_SIZE), count: BigInt(EVENTS_PAGE_SIZE), order: []}], {logger, logMessagePrefix: 'getStorageEvents'});
            if ('Thrown' in response) {
                throw response.Thrown;
            }
            if ('Err' in response) {
                throw new Error(i18.status.contractEventsUnavailable(getSingleEntryUnion(response.Err)?.type));
            }
            return {data: response.Ok.events, total: requireSafeInteger(response.Ok.total_count, i18.common.paginationRangeExceeded)};
        },
        [call, logger]
    );
    const list = useRemoteListWithUrlState(load, listOptions, logger, 'ContractEventsProvider');
    return useMemo(
        () => ({
            ...list,
            pagination: {
                ...DEFAULT_PAGINATION_CONFIG,
                current: list.displayedListState.currentPage,
                pageSize: EVENTS_PAGE_SIZE,
                total: list.listTotalSize,
                disabled: list.feature.status.inProgress,
                onChange: (currentPage: number) => list.updateListState({currentPage, pageSize: EVENTS_PAGE_SIZE})
            }
        }),
        [list]
    );
};
