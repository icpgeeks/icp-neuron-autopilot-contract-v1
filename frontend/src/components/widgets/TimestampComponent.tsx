import {formatTimestamp} from 'frontend/src/utils/core/date/format';

type Props = {value: Parameters<typeof formatTimestamp>[0]} & NonNullable<Parameters<typeof formatTimestamp>[1]>;

export const TimestampComponent = ({value, ...options}: Props) => <span className="gf-noWrap">{formatTimestamp(value, options)}</span>;
