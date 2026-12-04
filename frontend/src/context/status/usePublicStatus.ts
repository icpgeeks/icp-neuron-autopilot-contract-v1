import {useICCanisterCallContractAnonymous} from 'frontend/src/api/contract/useICCallContract';
import {useCallback, useEffect, useMemo, useRef} from 'react';
import {jsonStringify} from '../../utils/core/json/json';
import {reusePromiseWrapper} from '../../utils/core/promise/reusePromise';
import {useCanisterContext} from '../canister/CanisterProvider';
import {useCanisterMetadataStatus} from './useCanisterMetadataStatus';

function useTrackedRequest<T>(fetch: () => Promise<T>) {
    const pending = useRef<Promise<T>>();
    const refresh = useCallback(() => {
        const request = fetch();
        pending.current = request;
        return request.finally(() => {
            if (pending.current === request) {
                pending.current = undefined;
            }
        });
    }, [fetch]);
    return [pending, refresh] as const;
}

export const usePublicStatus = () => {
    const {logger} = useCanisterContext();
    const status = useICCanisterCallContractAnonymous('getCanisterStatus');
    const metrics = useICCanisterCallContractAnonymous('getCanisterMetrics');
    const certificate = useICCanisterCallContractAnonymous('getContractCertificate');
    const metadata = useCanisterMetadataStatus();
    const {call: callStatus} = status;
    const {call: callMetrics} = metrics;
    const {call: callCertificate} = certificate;
    const active = useRef(false);
    useEffect(() => {
        active.current = true;
        return () => {
            active.current = false;
        };
    }, []);
    const fetchStatus = useMemo(
        () =>
            reusePromiseWrapper(async () => {
                return await callStatus([], {
                    logger,
                    resetErrorOnBeforeRequest: false,
                    onResponseErrorBeforeExit: async (error) => {
                        throw new Error(jsonStringify(error));
                    }
                });
            }),
        [callStatus, logger]
    );
    const [statusRequest, requestStatus] = useTrackedRequest(fetchStatus);
    const refreshStatus = useCallback(async () => {
        await requestStatus();
    }, [requestStatus]);
    const {fetchCanisterMetadataStatus} = metadata;
    const [metadataRequest, refreshMetadata] = useTrackedRequest(fetchCanisterMetadataStatus);
    const readFreshControllers = useCallback(async () => {
        // Await the full shared promise so a pre-command request cannot satisfy this read.
        await statusRequest.current;
        if (!active.current) {
            throw new Error('Status session is no longer active');
        }
        const response = await requestStatus();
        if ('Thrown' in response) {
            throw response.Thrown;
        }
        if ('Err' in response) {
            throw new Error(jsonStringify(response.Err));
        }
        const controllers = response.Ok.canister_status_response.settings.controllers;
        if (active.current) {
            void refreshMetadata();
        }
        return controllers;
    }, [requestStatus, refreshMetadata, statusRequest]);
    const fetchCycles = useMemo(
        () =>
            reusePromiseWrapper(async () => {
                await callMetrics([], {
                    logger,
                    resetErrorOnBeforeRequest: false,
                    onResponseErrorBeforeExit: async (error) => {
                        throw new Error(jsonStringify(error));
                    }
                });
            }),
        [callMetrics, logger]
    );
    const [cyclesRequest, refreshCycles] = useTrackedRequest(fetchCycles);
    const fetchCertificate = useMemo(
        () =>
            reusePromiseWrapper(async () => {
                await callCertificate([], {
                    logger,
                    resetErrorOnBeforeRequest: false,
                    onResponseErrorBeforeExit: async (error) => {
                        throw new Error(jsonStringify(error));
                    }
                });
            }),
        [callCertificate, logger]
    );
    const [certificateRequest, refreshCertificate] = useTrackedRequest(fetchCertificate);
    const refreshPublicStatus = useCallback(
        async (shouldRefreshCanisterDetails: () => boolean = () => true) => {
            // Serialize each stream independently; stale shared work cannot satisfy an entry/focus refresh.
            await Promise.all([
                (async () => {
                    if (!shouldRefreshCanisterDetails()) {
                        return;
                    }
                    await statusRequest.current;
                    if (active.current && shouldRefreshCanisterDetails()) {
                        await refreshStatus();
                    }
                })(),
                (async () => {
                    await cyclesRequest.current;
                    if (active.current) {
                        await refreshCycles();
                    }
                })(),
                (async () => {
                    await certificateRequest.current;
                    if (active.current) {
                        await refreshCertificate();
                    }
                })(),
                (async () => {
                    if (!shouldRefreshCanisterDetails()) {
                        return;
                    }
                    await metadataRequest.current;
                    if (active.current && shouldRefreshCanisterDetails()) {
                        await refreshMetadata();
                    }
                })()
            ]);
        },
        [statusRequest, refreshStatus, cyclesRequest, refreshCycles, certificateRequest, refreshCertificate, metadataRequest, refreshMetadata]
    );
    return useMemo(
        () => ({
            readFreshControllers,
            refreshPublicStatus,
            status: {data: status.data?.canister_status_response, feature: status.feature, refresh: refreshStatus},
            cycles: {data: metrics.data?.metrics.cycles, feature: metrics.feature, refresh: refreshCycles},
            certificate: {data: certificate.data?.certificate, feature: certificate.feature, refresh: refreshCertificate},
            metadata: {
                data: {subnetId: metadata.subnetId},
                feature: metadata.feature,
                refresh: refreshMetadata
            }
        }),
        [
            readFreshControllers,
            refreshPublicStatus,
            status.data,
            status.feature,
            refreshStatus,
            metrics.data,
            metrics.feature,
            refreshCycles,
            certificate.data,
            certificate.feature,
            refreshCertificate,
            metadata.subnetId,
            metadata.feature,
            refreshMetadata
        ]
    );
};
