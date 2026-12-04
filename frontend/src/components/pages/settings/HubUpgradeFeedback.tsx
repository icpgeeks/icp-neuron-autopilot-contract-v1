import {useHubUpgradePermissionContext} from 'frontend/src/context/contract/HubUpgradePermissionProvider';
import {i18} from 'frontend/src/i18';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {PanelLoadingComponent} from '../../widgets/PanelLoadingComponent';
import {ErrorAlert} from '../../widgets/alert/ErrorAlert';
import {RequestError} from '../../widgets/alert/RequestError';
import {WarningAlert} from '../../widgets/alert/WarningAlert';

export const HubUpgradeFeedback = () => {
    const {feedback, sending, reading, retry} = useHubUpgradePermissionContext();
    switch (feedback.type) {
        case 'readError':
            return sending ? null : <RequestError message={feedback.message} retry={retry} loading={reading} />;
        case 'expired':
            return <WarningAlert message={i18.settings.certificateExpired} />;
        case 'commandError':
            return <ErrorAlert message={feedback.message} />;
        case 'loading':
            return sending ? null : <PanelLoadingComponent message={i18.settings.upgradesLoading} />;
        case 'none':
            return null;
        default:
            return assertNever(feedback);
    }
};
