import {AlertActionButton} from './AlertActionButton';
import {ErrorAlertWithAction} from './ErrorAlertWithAction';

type Props = {message: string; retry: () => Promise<void>; loading?: boolean; disabled?: boolean};

export const RequestError = ({message, retry, loading = false, disabled = loading}: Props) => (
    <ErrorAlertWithAction message={message} action={<AlertActionButton onClick={retry} loading={loading} disabled={disabled} />} />
);
