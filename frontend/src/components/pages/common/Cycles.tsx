import {Flex, Spin} from 'antd';
import {i18} from 'frontend/src/i18';
import {useAuthContext} from '../../../context/auth/AuthProvider';
import {usePublicStatusContext} from '../../../context/status/PublicStatusProvider';
import {useOwnerCycles} from '../../../context/status/useOwnerCycles';
import {useStorageContext} from '../../../context/storage/StorageProvider';
import {formatCycles} from '../../../utils/ic/cycles/format';
import {ExternalLinkToFAQAsQuestionMark} from '../../widgets/ExternalLinkToFAQAsQuestionMark';
import {RemoteValue} from '../../widgets/RemoteValue';

export const Cycles = ({compact = false}: {compact?: boolean}) => {
    const {identity} = useAuthContext();
    const {state: storage} = useStorageContext();
    const ownerCycles = useOwnerCycles();
    const {cycles} = usePublicStatusContext();
    if (identity && storage.type === 'loading') {
        return <Spin size="small" />;
    }
    const renderBalance = (balance: bigint) =>
        compact ? (
            <span className="gf-noWrap">{formatCycles(balance, 'short')}</span>
        ) : (
            <Flex gap={16} align="center">
                <span>{formatCycles(balance, 'long')}</span>
                <ExternalLinkToFAQAsQuestionMark label={i18.status.cyclesHelp} fragment="top-up" />
            </Flex>
        );
    return ownerCycles === undefined ? <RemoteValue request={cycles}>{renderBalance}</RemoteValue> : renderBalance(ownerCycles.current_cycles);
};
