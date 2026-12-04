import type {PaginationProps} from 'antd';
import {DEFAULT_PAGE_SIZE} from 'frontend/src/constants';

export const DEFAULT_PAGINATION_CONFIG: PaginationProps = {
    size: 'small',
    showLessItems: true,
    hideOnSinglePage: true,
    defaultPageSize: DEFAULT_PAGE_SIZE,
    defaultCurrent: 1,
    showSizeChanger: false,
    className: 'gf-noWrap'
};
