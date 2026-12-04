import {AlertActionButton} from 'frontend/src/components/widgets/alert/AlertActionButton';
import {ErrorAlertWithAction} from 'frontend/src/components/widgets/alert/ErrorAlertWithAction';
import {useCurrentCanisterIdContext} from 'frontend/src/context/canisterId/CurrentCanisterIdProvider';
import {i18} from 'frontend/src/i18';

export const CurrentCanisterIdLoadingErrorPanel = () => {
    const {feature, fetchCurrentCanisterId} = useCurrentCanisterIdContext();
    const loading = feature.status.inProgress;
    return <ErrorAlertWithAction message={i18.common.error.unableToLoadContractId} large action={<AlertActionButton onClick={fetchCurrentCanisterId} loading={loading} disabled={loading} />} />;
};
