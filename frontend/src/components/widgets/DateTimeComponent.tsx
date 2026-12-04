import {i18} from 'frontend/src/i18';
import {formatDateTime, formatDateTimeParts} from 'frontend/src/utils/core/date/format';
import {useMemo} from 'react';

export const DateTimeComponent = (props: {timeMillis: number | bigint; breakLines?: boolean; utc?: boolean}) => {
    return useMemo(() => {
        if (props.breakLines) {
            const {date, time} = formatDateTimeParts(props.timeMillis);
            return (
                <span className="gf-noWrap">
                    {date}
                    {time === undefined ? null : (
                        <>
                            <br />
                            {props.utc ? i18.common.timeUtc(time) : time}
                        </>
                    )}
                </span>
            );
        }
        const value = formatDateTime(props.timeMillis);
        return <span className="gf-noWrap">{props.utc ? i18.common.timeUtc(value) : value}</span>;
    }, [props.breakLines, props.timeMillis, props.utc]);
};
