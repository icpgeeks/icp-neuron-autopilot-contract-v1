import {i18} from 'frontend/src/i18';
import {DefaultButton} from '../button/DefaultButton';

type Props = {
    onClick: () => void;
    loading?: boolean;
    disabled?: boolean;
    compact?: boolean;
};

export const AlertActionButton = ({onClick, loading, disabled, compact = false}: Props) => (
    <DefaultButton onClick={onClick} loading={loading} disabled={disabled} block={!compact} size={compact ? 'small' : undefined}>
        {i18.common.button.retryButton}
    </DefaultButton>
);
