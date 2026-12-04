import {Flex} from 'antd';
import {i18} from 'frontend/src/i18';
import {useCyclesWarning} from '../../../../context/status/useCyclesWarning';
import {ErrorAlert} from '../../../widgets/alert/ErrorAlert';
import {WarningAlert} from '../../../widgets/alert/WarningAlert';
import {ExternalLinkToFAQAsQuestionMark} from '../../../widgets/ExternalLinkToFAQAsQuestionMark';

export const CyclesBanner = () => {
    const warning = useCyclesWarning();
    if (!warning) {
        return null;
    }
    const critical = warning === 'critical';
    const props = {
        message: (
            <div>
                <Flex justify="space-between" gap={8}>
                    <div className="gf-strong">{critical ? i18.toolbar.cyclesBalanceIsCriticallyLow : i18.toolbar.cyclesBalanceIsLow}</div>
                    <ExternalLinkToFAQAsQuestionMark label={i18.status.cyclesHelp} fragment="top-up" />
                </Flex>
                <div>{i18.toolbar.topUpThisCanisterToKeepTheContractRunning}</div>
            </div>
        ),
        large: true
    };
    return <div className="skBanner">{critical ? <ErrorAlert {...props} /> : <WarningAlert {...props} />}</div>;
};
