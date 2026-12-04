import {List} from 'antd';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import type {LatestRunValue} from '../../../context/storage/latestRunPresentation';
import {KeyValueRow} from '../../widgets/KeyValueRow';

export const ReportActionRow = ({neuronId, result}: {neuronId: bigint; result: LatestRunValue}) => (
    <List.Item>
        <div className="gf-width-100">
            <KeyValueRow label={i18.report.neuronTitle(formatInteger(neuronId))} value={<span className={result.className}>{result.label}</span>} justify="space-between" align="start" gap={8} wrap />
        </div>
    </List.Item>
);
