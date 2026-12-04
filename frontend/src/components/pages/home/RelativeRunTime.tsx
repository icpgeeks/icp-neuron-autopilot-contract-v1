import {formatDateAgo, formatTimestamp} from 'frontend/src/utils/core/date/format';
import {useEffect, useState} from 'react';
import {AbstractPopover} from '../../widgets/AbstractPopover';
import {DateTimeComponent} from '../../widgets/DateTimeComponent';

export const RelativeRunTime = ({timeMillis}: {timeMillis: bigint}) => {
    const [, setTick] = useState(0);
    useEffect(() => {
        const timer = window.setInterval(() => setTick((previous) => previous + 1), 30_000);
        return () => window.clearInterval(timer);
    }, []);
    return (
        <AbstractPopover
            content={<DateTimeComponent timeMillis={timeMillis} utc />}
            trigger={['hover', 'click', 'focus']}
            placement="top"
            mouseEnterDelay={0.5}
            body={
                <button type="button" className="gf-relative-run-time gf-noWrap" aria-label={formatTimestamp(timeMillis)}>
                    {formatDateAgo(timeMillis)}
                </button>
            }
        />
    );
};
