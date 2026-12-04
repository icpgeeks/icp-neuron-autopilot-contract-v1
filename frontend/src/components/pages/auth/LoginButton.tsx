import {i18} from 'frontend/src/i18';
import {useAuthContext} from '../../../context/auth/AuthProvider';
import {useConnectModal} from '../../../context/auth/ConnectModalProvider';
import {PrimaryButton} from '../../widgets/button/PrimaryButton';

export const LoginButton = ({label = i18.auth.connect}: {label?: string}) => {
    const {identity, busy} = useAuthContext();
    const {openConnectModal} = useConnectModal();
    if (identity) {
        return null;
    }
    return (
        <PrimaryButton block className="gf-multiline-button" loading={busy} disabled={busy} onClick={openConnectModal}>
            {label}
        </PrimaryButton>
    );
};
