import {useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {toError} from 'frontend/src/utils/core/error/toError';
import {useFeature} from 'frontend/src/utils/core/feature/feature';
import {delayPromise} from 'frontend/src/utils/core/promise/promiseUtils';
import {reusePromiseWrapper} from 'frontend/src/utils/core/promise/reusePromise';
import type {LogEntry} from 'frontend/src/utils/logger/Logger';
import {useCallback, useMemo, useRef, useState} from 'react';

export const useLoggerEvents = () => {
    const {logger} = useCanisterContext();
    const [events, setEvents] = useState<Array<LogEntry>>();
    const [feature, updateFeature] = useFeature();
    const generation = useRef(0);
    const invalidate = useCallback(() => {
        ++generation.current;
    }, []);
    const fetchEvents = useCallback(async () => {
        const request = ++generation.current;
        updateFeature({status: {inProgress: true}});
        try {
            await delayPromise(300);
            if (request !== generation.current || !logger.isEnabled()) {
                return;
            }
            logger.log('fetchLoggerEvents request');
            const start = performance.now();
            const result = logger.getAllMessages().reverse();
            const duration = Number.parseFloat((performance.now() - start).toFixed(2));
            logger.log(`fetchLoggerEvents response[${duration}ms]`, {numberOfEvents: result.length});
            if (request !== generation.current) {
                return;
            }
            setEvents(result);
            updateFeature({status: {inProgress: false, loaded: true}, error: {isError: false, error: undefined}});
        } catch (cause) {
            logger.error('fetchLoggerEvents error', cause);
            if (request === generation.current) {
                updateFeature({status: {inProgress: false, loaded: true}, error: {isError: true, error: toError(cause)}});
            }
        }
    }, [logger, updateFeature]);
    const getEventsForExport = useCallback(() => (logger.isEnabled() ? events : undefined), [events, logger]);
    // eslint-disable-next-line react-hooks/refs -- reusePromiseWrapper stores the callback without invoking it during render.
    const refresh = useMemo(() => reusePromiseWrapper(fetchEvents), [fetchEvents]);
    return useMemo(() => ({events, feature, refresh, invalidate, getEventsForExport}), [events, feature, refresh, invalidate, getEventsForExport]);
};
