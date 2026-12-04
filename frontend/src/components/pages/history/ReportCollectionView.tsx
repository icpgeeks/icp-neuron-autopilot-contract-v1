import {nonNullish} from '@dfinity/utils';
import {Flex, type PaginationProps} from 'antd';
import {i18} from 'frontend/src/i18';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useEffect, useState, type ReactNode} from 'react';
import type {ReportCollection, ReportPage} from 'src/declarations/contract/contract.did';
import {ReportUnavailableError} from '../../../context/runReports/reportResponse';
import {useRunRecords} from '../../../context/runReports/useRunRecords';
import {jsonStringify} from '../../../utils/core/json/json';
import {PanelLoadingComponent} from '../../widgets/PanelLoadingComponent';
import {RequestError} from '../../widgets/alert/RequestError';
import {WarningAlert} from '../../widgets/alert/WarningAlert';
import {DataEmptyStub} from '../../widgets/stub/DataEmptyStub';

type Props = {
    runId: bigint;
    collection: ReportCollection;
    onEvicted: () => void;
    pageSize?: number;
    emptyText?: string;
    getWarning?: (page: ReportPage) => string | undefined;
    children: (page: ReportPage, pagination: PaginationProps | false, loading: boolean) => ReactNode;
};

export const ReportCollectionView = (props: Props) => {
    return <Page key={`${props.runId}:${jsonStringify(props.collection)}:${props.pageSize}`} {...props} />;
};

const Page = ({runId, collection, onEvicted, pageSize, emptyText = i18.report.noRecordsInThisSection, getWarning, children}: Props) => {
    // The parent key remounts this page whenever the run, collection or page size changes.
    const [stableCollection] = useState(collection);
    const {state, refresh, fetching, invalidate, pagination} = useRunRecords(runId, stableCollection, pageSize);
    const evicted = state.type === 'notAvailable' && state.error instanceof ReportUnavailableError && state.error.kind === 'RunEvicted';
    useEffect(() => {
        void refresh();
        return invalidate;
    }, [refresh, invalidate]);
    useEffect(() => {
        if (evicted) {
            onEvicted();
        }
    }, [evicted, onEvicted]);
    const {total, pageSize: currentPageSize} = pagination;
    const paginationNotNeeded = nonNullish(total) && nonNullish(currentPageSize) && total <= currentPageSize;
    const collectionPagination = paginationNotNeeded ? false : pagination;
    switch (state.type) {
        case 'loading':
            return <PanelLoadingComponent message={i18.report.loadingReportRecords} />;
        case 'notAvailable':
            return evicted ? null : <RequestError message={i18.common.error.unableTo} retry={refresh} loading={fetching} />;
        case 'available': {
            const warning = getWarning?.(state.data);
            const content = state.data.total_count > 0n ? children(state.data, collectionPagination, fetching) : nonNullish(warning) ? null : <DataEmptyStub description={emptyText} />;
            return nonNullish(warning) ? (
                <Flex vertical gap={16}>
                    <WarningAlert message={warning} />
                    {content}
                </Flex>
            ) : (
                content
            );
        }
        default:
            return assertNever(state);
    }
};
