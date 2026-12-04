import {fromNullable} from '@dfinity/utils';
import {extractValidPositiveInteger} from 'frontend/src/utils/core/number/transform';
import {useEffect, useMemo, useRef} from 'react';
import {usePageFocus} from '../../hook/usePageFocus';
import {formatDuration, formatTimestamp} from '../../utils/core/date/format';
import {getSafeTimerTimeout, getSafeTimerTimeoutTillUTCMillis} from '../../utils/core/timer/timer';
import {useAuthContext} from '../auth/AuthProvider';
import {useCanisterContext} from '../canister/CanisterProvider';
import {useStorageContext} from './StorageProvider';

const ACTIVE_RUN_FETCH_INTERVAL_MILLIS = 1_000;
const SCHEDULE_FETCH_OFFSET_MILLIS = 3_000;
const FOCUS_DEBOUNCE_MILLIS = 500;

export const StorageAutoFetcher = () => {
    const {ownerSnapshot, refresh, fetching} = useStorageContext();
    const {identity} = useAuthContext();
    const hasOwnerSnapshot = ownerSnapshot !== undefined;
    const {rootLogger} = useCanisterContext();
    const logger = useMemo(() => rootLogger.createChild('[StorageAutoFetcher]'), [rootLogger]);
    const [isFocused] = usePageFocus({debounceMs: FOCUS_DEBOUNCE_MILLIS});
    const previousFocus = useRef(isFocused);

    useEffect(() => {
        const returnedToPage = isFocused && !previousFocus.current;
        previousFocus.current = isFocused;
        // If a storage read is already in progress, refresh() reuses it without queuing another read.
        if (returnedToPage) {
            logger.debug('Focus returned: getStorageInformation requested');
            void refresh();
        }
    }, [isFocused, logger, refresh]);

    useEffect(() => {
        if (!identity || !hasOwnerSnapshot) {
            return;
        }
        const refreshOnReconnect = () => {
            logger.debug('Connection restored: getStorageInformation requested');
            void refresh();
        };
        window.addEventListener('online', refreshOnReconnect);
        return () => window.removeEventListener('online', refreshOnReconnect);
    }, [identity, hasOwnerSnapshot, logger, refresh]);

    useEffect(() => {
        if (!identity || !ownerSnapshot || fetching) {
            logger.debug('getStorageInformation scheduling skipped', {
                hasIdentity: !!identity,
                hasOwnerSnapshot: !!ownerSnapshot,
                requestInProgress: fetching
            });
            return;
        }
        const {run, schedule_processing} = ownerSnapshot.state;
        let delay = ACTIVE_RUN_FETCH_INTERVAL_MILLIS;
        if (fromNullable(run) === undefined) {
            const scheduledTime = extractValidPositiveInteger(fromNullable(schedule_processing)?.time);
            if (scheduledTime === undefined || scheduledTime === 0) {
                logger.debug('getStorageInformation scheduling skipped: no run or schedule');
                return;
            }
            delay = getSafeTimerTimeout(getSafeTimerTimeoutTillUTCMillis(scheduledTime) + SCHEDULE_FETCH_OFFSET_MILLIS);
        }
        let fired = false;
        const timer = window.setTimeout(() => {
            fired = true;
            logger.debug('getStorageInformation timer fired', {timer});
            void refresh();
        }, delay);
        logger.debug('getStorageInformation scheduled', {
            timer,
            delayMillis: delay,
            duration: formatDuration(delay, {showMillis: true}),
            scheduledAt: formatTimestamp(Date.now() + delay)
        });
        return () => {
            window.clearTimeout(timer);
            if (!fired) {
                logger.debug('getStorageInformation timer cancelled', {timer});
            }
        };
    }, [identity, ownerSnapshot, fetching, logger, refresh]);

    return null;
};
