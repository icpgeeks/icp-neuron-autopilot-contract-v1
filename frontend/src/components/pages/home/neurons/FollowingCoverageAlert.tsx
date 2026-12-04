import {i18} from 'frontend/src/i18';
import {WarningAlert} from '../../../widgets/alert/WarningAlert';

export const FollowingCoverageAlert = () => <WarningAlert message={i18.neurons.followingNotConfigured} />;
