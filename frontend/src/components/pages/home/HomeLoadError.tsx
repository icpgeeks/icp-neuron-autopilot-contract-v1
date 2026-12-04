import {i18} from 'frontend/src/i18';
import {AlertActionButton} from '../../widgets/alert/AlertActionButton';
import {ErrorAlertWithAction} from '../../widgets/alert/ErrorAlertWithAction';

export const HomeLoadError = ({retry, loading}: {retry: () => Promise<void>; loading: boolean}) => (
    <ErrorAlertWithAction message={i18.home.unableToLoadContract} large action={<AlertActionButton onClick={retry} loading={loading} disabled={loading} />} />
);
