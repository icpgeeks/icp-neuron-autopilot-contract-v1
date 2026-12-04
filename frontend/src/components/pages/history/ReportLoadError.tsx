import {i18} from 'frontend/src/i18';
import {RequestError} from '../../widgets/alert/RequestError';

export const ReportLoadError = ({retry, loading}: {retry: () => Promise<void>; loading: boolean}) => <RequestError message={i18.common.error.unableTo} retry={retry} loading={loading} />;
