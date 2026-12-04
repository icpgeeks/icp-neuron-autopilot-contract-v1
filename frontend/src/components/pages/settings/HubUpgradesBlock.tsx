import {Flex} from 'antd';
import {useHubUpgradePermissionContext} from 'frontend/src/context/contract/HubUpgradePermissionProvider';
import {i18} from 'frontend/src/i18';
import {useState} from 'react';
import {PanelLoadingComponent} from '../../widgets/PanelLoadingComponent';
import {DefaultButton} from '../../widgets/button/DefaultButton';
import {HubUpgradeFeedback} from './HubUpgradeFeedback';
import {UpgradeModeModal} from './UpgradeModeModal';

export const HubUpgradesBlock = () => {
    const {permission, disabled, feedback} = useHubUpgradePermissionContext();
    const [target, setTarget] = useState<boolean>();
    if (target === undefined && feedback.type === 'loading') {
        return <PanelLoadingComponent message={i18.settings.upgradesLoading} />;
    }
    return (
        <Flex vertical gap={16}>
            {target === undefined ? <HubUpgradeFeedback /> : null}
            {permission.type === 'available' ? (
                <DefaultButton danger block disabled={disabled || target !== undefined} onClick={() => setTarget(!permission.enabled)}>
                    {permission.enabled ? i18.settings.upgradeMode.disableButton : i18.settings.upgradeMode.enableButton}
                </DefaultButton>
            ) : null}
            {target !== undefined ? <UpgradeModeModal enabled={target} onClose={() => setTarget(undefined)} /> : null}
        </Flex>
    );
};
