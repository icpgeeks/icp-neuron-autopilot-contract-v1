import {fromNullable, nonNullish, uint8ArrayToHexString} from '@dfinity/utils';
import {Flex} from 'antd';
import {useCurrentCanisterIdContext} from 'frontend/src/context/canisterId/CurrentCanisterIdProvider';
import {i18} from 'frontend/src/i18';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useCallback} from 'react';
import {usePublicStatusContext} from '../../../../context/status/PublicStatusProvider';
import {useRefreshStatusCycles} from '../../../../context/status/useRefreshStatusCycles';
import {formatMemoryBytes} from '../../../../utils/core/memory/format';
import {formatAdaptiveNumber} from '../../../../utils/core/number/format';
import {getSingleEntryUnion} from '../../../../utils/core/typescript/typescriptAddons';
import {formatCycles} from '../../../../utils/ic/cycles/format';
import {KeyValueVertical} from '../../../widgets/KeyValueVertical';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelHeader} from '../../../widgets/PanelHeader';
import {RemoteValue} from '../../../widgets/RemoteValue';
import {ReloadIconButton} from '../../../widgets/button/ReloadIconButton';
import {CopyableUIDComponent} from '../../../widgets/uid/CopyableUIDComponent';
import {Cycles} from '../../common/Cycles';

export const CanisterId = () => {
    const {canisterId, feature, fetchCurrentCanisterId} = useCurrentCanisterIdContext();
    return <RemoteValue request={{data: canisterId, feature, refresh: fetchCurrentCanisterId}}>{(principal) => <CopyableUIDComponent uid={principal.toText()} />}</RemoteValue>;
};

export const CanisterStatusPanel = () => {
    const {status, cycles, metadata} = usePublicStatusContext();
    const {refresh: refreshStatus} = status;
    const refreshCycles = useRefreshStatusCycles();
    const {refresh: refreshMetadata} = metadata;
    const refreshAll = useCallback(async () => {
        await Promise.all([refreshStatus(), refreshCycles(), refreshMetadata()]);
    }, [refreshStatus, refreshCycles, refreshMetadata]);
    const inProgress = status.feature.status.inProgress || cycles.feature.status.inProgress || metadata.feature.status.inProgress;
    const loaded = status.feature.status.loaded && cycles.feature.status.loaded && metadata.feature.status.loaded;
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <Flex justify="space-between">
                    <PanelHeader title={i18.status.canisterStatus} />
                    <ReloadIconButton aria-label={i18.status.refreshCanisterStatus} disabled={inProgress || !loaded} loading={inProgress} onClick={() => void refreshAll()} />
                </Flex>
                <Flex vertical gap={8}>
                    <Flex vertical gap={8}>
                        <KeyValueVertical label={i18.common.canisterId} value={<CanisterId />} />
                        <KeyValueVertical valueClassName="gf-noWrap" label={i18.status.cycles} value={<Cycles />} />
                        <KeyValueVertical
                            valueClassName="gf-noWrap"
                            label={i18.toolbar.status}
                            value={<RemoteValue request={status}>{(data) => getSingleEntryUnion(data.status)?.type}</RemoteValue>}
                        />
                        <KeyValueVertical
                            valueClassName="gf-noWrap"
                            label={i18.status.memorySize}
                            value={<RemoteValue request={status}>{(data) => formatMemoryBytes(data.memory_size)}</RemoteValue>}
                        />
                        <KeyValueVertical
                            valueClassName="gf-noWrap"
                            label={i18.status.idleCyclesBurnedPerDay}
                            value={<RemoteValue request={status}>{(data) => formatCycles(data.idle_cycles_burned_per_day, 'long')}</RemoteValue>}
                        />
                        <KeyValueVertical
                            valueClassName="gf-noWrap"
                            label={i18.status.reservedCycles}
                            value={<RemoteValue request={status}>{(data) => formatCycles(data.reserved_cycles, 'long')}</RemoteValue>}
                        />
                        <KeyValueVertical
                            valueClassName="gf-noWrap"
                            label={i18.status.requestPayloadTotal}
                            value={<RemoteValue request={status}>{(data) => formatMemoryBytes(data.query_stats.request_payload_bytes_total)}</RemoteValue>}
                        />
                        <KeyValueVertical
                            valueClassName="gf-noWrap"
                            label={i18.status.responsePayloadTotal}
                            value={<RemoteValue request={status}>{(data) => formatMemoryBytes(data.query_stats.response_payload_bytes_total)}</RemoteValue>}
                        />
                        <KeyValueVertical
                            valueClassName="gf-noWrap"
                            label={i18.status.numberOfCalls}
                            value={<RemoteValue request={status}>{(data) => formatAdaptiveNumber(data.query_stats.num_calls_total)}</RemoteValue>}
                        />
                        <KeyValueVertical
                            valueClassName="gf-noWrap"
                            label={i18.status.numberOfInstructions}
                            value={<RemoteValue request={status}>{(data) => formatAdaptiveNumber(data.query_stats.num_instructions_total)}</RemoteValue>}
                        />
                        <KeyValueVertical
                            label={i18.status.logVisibility}
                            value={<RemoteValue request={status}>{(data) => <LogVisibilityValue value={data.settings.log_visibility} />}</RemoteValue>}
                        />
                    </Flex>
                    <CanisterMetadataStatusContent />
                </Flex>
            </Flex>
        </PanelCard>
    );
};

export const CanisterMetadataStatusContent = () => {
    const {status, metadata} = usePublicStatusContext();
    return (
        <Flex vertical gap={8}>
            <KeyValueVertical
                label={i18.status.controllers}
                value={
                    <RemoteValue request={status}>
                        {(data) =>
                            data.settings.controllers.length ? (
                                <div>
                                    {data.settings.controllers.map((controller) => (
                                        <div key={controller.toText()}>{controller.toText()}</div>
                                    ))}
                                </div>
                            ) : (
                                i18.common.noControllers
                            )
                        }
                    </RemoteValue>
                }
            />
            <KeyValueVertical
                label={i18.status.moduleHash}
                value={
                    <RemoteValue request={status}>
                        {(data) => {
                            const moduleHash = fromNullable(data.module_hash);
                            return nonNullish(moduleHash) ? <CopyableUIDComponent uid={uint8ArrayToHexString(moduleHash)} /> : i18.common.noModuleHash;
                        }}
                    </RemoteValue>
                }
            />
            <KeyValueVertical label={i18.status.wasmBinarySize} value={<RemoteValue request={status}>{(data) => formatMemoryBytes(data.memory_metrics.wasm_binary_size)}</RemoteValue>} />
            <KeyValueVertical label={i18.status.subnetId} value={<RemoteValue request={{...metadata, data: metadata.data.subnetId}}>{(subnetId) => subnetId}</RemoteValue>} />
        </Flex>
    );
};

type LogVisibility = NonNullable<ReturnType<typeof usePublicStatusContext>['status']['data']>['settings']['log_visibility'];
const LogVisibilityValue = ({value}: {value: LogVisibility}) => {
    const visibility = getSingleEntryUnion(value);
    if (!visibility) {
        return <>{i18.common.unavailable}</>;
    }
    switch (visibility.type) {
        case 'allowed_viewers':
            return (
                <Flex vertical>
                    <span>{i18.status.allowedViewers}</span>
                    {visibility.state.map((viewer) => (
                        <span key={viewer.toText()}>{viewer.toText()}</span>
                    ))}
                </Flex>
            );
        case 'public':
            return <>{i18.status.public}</>;
        case 'controllers':
            return <>{i18.status.controllers}</>;
        default:
            return assertNever(visibility);
    }
};
