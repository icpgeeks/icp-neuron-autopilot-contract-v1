import {secondsToDuration, type I18nSecondsToDuration} from '@dfinity/utils';
import dayjs from 'dayjs';
import relativeTime from 'dayjs/plugin/relativeTime';
import utc from 'dayjs/plugin/utc';
import {i18} from 'frontend/src/i18';
import {formatInteger} from '../number/format';
import {toSafeInteger} from '../number/transform';
import {MILLIS_PER_SECOND} from './constants';
import {getRemainingDurationMillis} from './duration';
import {secondsToMillis, toDateMillis} from './transform';

/**
 * Set default locale to "en"
 */
dayjs.locale('en');
/**
 * Set default timezone to UTC
 */
dayjs.extend(utc);
/**
 * Enable relative time plugin
 */
dayjs.extend(relativeTime);
dayjs.utc();

const DATE_FORMAT = 'YYYY/MM/DD';
const TIME_FORMAT = 'HH:mm:ss';

type Timestamp = bigint | number;

const invalidTimestamp = (value: Timestamp | undefined, fallback = i18.common.unavailable): string => (value === undefined ? fallback : i18.common.outsideDateRange(formatInteger(value)));

export const formatDateAgo = (timeMillis: Timestamp, withoutSuffix?: boolean): string => {
    const millis = toDateMillis(timeMillis);
    return millis === undefined ? invalidTimestamp(timeMillis) : dayjs(millis).utc().fromNow(withoutSuffix);
};

export const formatDateRelativeTo = (timeMillis: Timestamp, referenceMillis: Timestamp): string => {
    const millis = toDateMillis(timeMillis);
    const reference = toDateMillis(referenceMillis);
    if (millis === undefined) {
        return invalidTimestamp(timeMillis);
    }
    return reference === undefined ? invalidTimestamp(referenceMillis) : dayjs(millis).utc().from(dayjs(reference).utc());
};

export const formatDateTime = (timeMillis: Timestamp): string => {
    const millis = toDateMillis(timeMillis);
    return millis === undefined ? invalidTimestamp(timeMillis) : dayjs(millis).utc().format(`${DATE_FORMAT} ${TIME_FORMAT}`);
};

const formatDate = (timeMillis: Timestamp): string => {
    const millis = toDateMillis(timeMillis);
    return millis === undefined ? invalidTimestamp(timeMillis) : dayjs(millis).utc().format(DATE_FORMAT);
};

const formatTime = (timeMillis: Timestamp): string => {
    const millis = toDateMillis(timeMillis);
    return millis === undefined ? invalidTimestamp(timeMillis) : dayjs(millis).utc().format(TIME_FORMAT);
};

export const formatDateTimeParts = (timeMillis: Timestamp): {date: string; time?: string} => {
    const millis = toDateMillis(timeMillis);
    return millis === undefined ? {date: invalidTimestamp(timeMillis)} : {date: formatDate(millis), time: formatTime(millis)};
};

export const formatTimestamp = (value: Timestamp | undefined, options: {unit?: 'millis' | 'seconds'; utcSuffix?: boolean; fallback?: string} = {}): string => {
    const {unit = 'millis', utcSuffix = true, fallback = i18.common.unavailable} = options;
    const rawMillis = value === undefined ? undefined : unit === 'seconds' ? secondsToMillis(value) : value;
    const millis = toDateMillis(rawMillis);
    if (millis === undefined) {
        return invalidTimestamp(rawMillis, fallback);
    }
    const date = formatDateTime(millis);
    return utcSuffix ? i18.common.timeUtc(date) : date;
};

const i18nSecondsToDurationShort: I18nSecondsToDuration = {
    year: 'y',
    year_plural: 'y',
    month: 'mo',
    month_plural: 'mo',
    day: 'd',
    day_plural: 'd',
    hour: 'h',
    hour_plural: 'h',
    minute: 'm',
    minute_plural: 'm',
    second: 's',
    second_plural: 's'
};

type DurationFormatOptions = {shortI18?: boolean; showMillis?: boolean; firstTokenOnly?: boolean};

export const formatDuration = (valueMillis: number | bigint, options: DurationFormatOptions = {}): string | undefined => {
    const durationMillis = typeof valueMillis === 'bigint' ? toSafeInteger(valueMillis) : Number.isFinite(valueMillis) && Math.abs(valueMillis) <= Number.MAX_SAFE_INTEGER ? valueMillis : undefined;
    if (durationMillis === undefined || durationMillis < 0) {
        return i18.common.milliseconds(formatInteger(valueMillis));
    }
    if (durationMillis === 0) {
        return '0';
    }
    const {showMillis = false, firstTokenOnly = false} = options;
    if (durationMillis < MILLIS_PER_SECOND) {
        if (showMillis) {
            return `${durationMillis} ms`;
        }
        return undefined;
    }
    const {shortI18 = false} = options;
    const value = secondsToDuration({seconds: BigInt(Math.floor(durationMillis / MILLIS_PER_SECOND)), i18n: shortI18 ? i18nSecondsToDurationShort : undefined});
    if (firstTokenOnly) {
        const firstSpaceIndex = value.indexOf(',');
        if (firstSpaceIndex !== -1) {
            return value.slice(0, firstSpaceIndex);
        }
    }
    return value;
};

export const formatDurationSeconds = (seconds: number | bigint, options?: DurationFormatOptions): string | undefined => formatDuration(secondsToMillis(seconds), options);

export const formatRemainingDuration = (timeMillis: Timestamp | undefined, options?: DurationFormatOptions): string | undefined => {
    const time = toDateMillis(timeMillis);
    return time === undefined ? undefined : formatDuration(getRemainingDurationMillis(time), options);
};
