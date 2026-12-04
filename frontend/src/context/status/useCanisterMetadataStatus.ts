import {assertNonNullish} from '@dfinity/utils';
import {CanisterStatus} from '@icp-sdk/core/agent';
import {useAgentContext} from 'frontend/src/context/agent/AgentProvider';
import {useCurrentCanisterIdContext} from 'frontend/src/context/canisterId/CurrentCanisterIdProvider';
import {toError} from 'frontend/src/utils/core/error/toError';
import {type Feature, useFeature} from 'frontend/src/utils/core/feature/feature';
import {reusePromiseWrapper} from 'frontend/src/utils/core/promise/reusePromise';
import {isNonEmptyString} from 'frontend/src/utils/core/string/string';
import {hasProperty} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {safeCall} from 'frontend/src/utils/ic/api/safeCall';
import {useEffect, useMemo, useRef, useState} from 'react';
import {useCanisterContext} from '../canister/CanisterProvider';
import {caughtErrorMessage} from '../logger/loggerConstants';

type Status = CanisterStatus.Status;
type SubnetStatus = CanisterStatus.SubnetStatus;

type Context = {
    subnetId: string | undefined;

    feature: Feature;
    fetchCanisterMetadataStatus: () => Promise<void>;
};

export const useCanisterMetadataStatus = (): Context => {
    const {logger} = useCanisterContext();
    const {getAnonymousAgent} = useAgentContext();
    const {getCanisterId} = useCurrentCanisterIdContext();

    const active = useRef(false);
    useEffect(() => {
        active.current = true;
        return () => {
            active.current = false;
        };
    }, []);
    const [subnetId, setSubnetId] = useState<string | undefined>(undefined);
    const [feature, updateFeature] = useFeature();

    const fetchCanisterMetadataStatus = useMemo(
        () =>
            reusePromiseWrapper(async () => {
                const logMessagePrefix = `useCanisterMetadataStatus:`;
                try {
                    updateFeature({status: {inProgress: true}});
                    const canisterId = await getCanisterId();
                    const anonymousAgent = await getAnonymousAgent();
                    if (!active.current) {
                        return;
                    }
                    assertNonNullish(anonymousAgent, 'noAgent');

                    const call = safeCall(CanisterStatus.request, {
                        logger: logger,
                        logMessagePrefix,
                        argsToLog: [{canisterId}]
                    });
                    const response = await call({
                        agent: anonymousAgent,
                        canisterId,
                        paths: ['subnet']
                    });
                    if (!active.current) {
                        return;
                    }
                    if (hasProperty(response, 'Ok')) {
                        const subnetId = parseSubnetId(response.Ok.get('subnet'));
                        logger.debug(`${logMessagePrefix} parsed subnet ID`, {subnetId});
                        setSubnetId(subnetId);
                        updateFeature({
                            status: {inProgress: false, loaded: true},
                            error: {isError: false, error: undefined}
                        });
                    } else {
                        throw response.Thrown;
                    }
                } catch (e) {
                    if (!active.current) {
                        return;
                    }
                    logger.error(caughtErrorMessage(logMessagePrefix), e);
                    setSubnetId(undefined);
                    updateFeature({
                        status: {inProgress: false, loaded: true},
                        error: {isError: true, error: toError(e)}
                    });
                }
            }),
        [getAnonymousAgent, getCanisterId, updateFeature, logger]
    );

    return useMemo<Context>(
        () => ({
            subnetId,

            feature,
            fetchCanisterMetadataStatus
        }),
        [subnetId, feature, fetchCanisterMetadataStatus]
    );
};

const parseSubnetId = (subnet: Status | undefined): string | undefined => {
    const subnetId = (subnet as SubnetStatus | null | undefined)?.subnetId;
    return isNonEmptyString(subnetId) ? subnetId : undefined;
};
