import {Flex} from 'antd';
import {i18} from 'frontend/src/i18';
import {isTimeReached} from 'frontend/src/utils/core/date/duration';
import {usePublicStatusContext} from '../../../../context/status/PublicStatusProvider';
import {useDynamicTickForTargetTime} from '../../../../hook/useDynamicTickForTargetTime';
import {formatRemainingDuration} from '../../../../utils/core/date/format';
import {DateTimeComponent} from '../../../widgets/DateTimeComponent';
import {ExternalLinkToFAQAsQuestionMark} from '../../../widgets/ExternalLinkToFAQAsQuestionMark';
import {RemoteValue} from '../../../widgets/RemoteValue';

export const CertificateExpirationDate = () => {
    const {certificate} = usePublicStatusContext();
    useDynamicTickForTargetTime(certificate.data?.contract_certificate.expiration);
    return (
        <RemoteValue request={certificate}>
            {(data) => {
                const expiration = data.contract_certificate.expiration;
                const remaining = formatRemainingDuration(expiration, {showMillis: true});
                return (
                    <Flex vertical>
                        <DateTimeComponent timeMillis={expiration} />
                        <Flex gap={16} align="center">
                            {isTimeReached(expiration) ? (
                                <span className="gf-ant-color-error">{i18.toolbar.expired}</span>
                            ) : remaining === undefined ? null : (
                                <span>{i18.status.expiresIn(remaining)}</span>
                            )}
                            <ExternalLinkToFAQAsQuestionMark label={i18.status.certificateHelp} fragment="contract-certificate" />
                        </Flex>
                    </Flex>
                );
            }}
        </RemoteValue>
    );
};
