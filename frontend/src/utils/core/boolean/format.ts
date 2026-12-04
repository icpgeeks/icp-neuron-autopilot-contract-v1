import {i18} from 'frontend/src/i18';

export const formatBoolean = (value: boolean | undefined, fallback = i18.common.unspecified): string => (value === undefined ? fallback : value ? i18.common.yes : i18.common.no);
