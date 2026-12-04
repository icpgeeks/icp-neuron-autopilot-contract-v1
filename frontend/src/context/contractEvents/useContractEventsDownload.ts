import {useCallback, useLayoutEffect, useMemo, useRef, useState} from 'react';
import type {StorageEventsSnapshotArgs} from 'src/declarations/contract/contract.did';
import type {ContractCanister} from '../../api/contract/ContractCanister';
import {CONTRACT_EVENTS_DOWNLOAD_MAX_BYTES, CONTRACT_EVENTS_DOWNLOAD_SAVE_GRACE_MS} from '../../constants';
import {downloadBlobAsFile, downloadFileFromUrl} from '../../utils/core/file/downloadBlobAsFile';
import {safeCall} from '../../utils/ic/api/safeCall';
import {useCanisterContext} from '../canister/CanisterProvider';
import {ContractEventsFileSizeError, openContractEventsDownloadFile, type ContractEventsDownloadFile} from './contractEventsDownloadFile';
import {downloadContractEventsSnapshot, SnapshotDownloadError, type SnapshotFailure} from './contractEventsSnapshotDownload';
import {SnapshotSerializationError} from './contractEventsSnapshotSpool';

export type ContractEventsDownloadFailure = SnapshotFailure | 'serialization' | 'storage';
type Progress = {completed: bigint; total?: bigint};
type DownloadState =
    | {type: 'idle'}
    | {type: 'downloading' | 'retry'; progress: Progress}
    | {type: 'ready'; progress: Progress; saveFailed: boolean}
    | {type: 'failed'; reason: ContractEventsDownloadFailure};

type Download = {
    progress: Progress;
    bytes: number;
    file?: ContractEventsDownloadFile;
    blob?: Blob;
    downloadUrl?: string;
    lastSaveAt?: number;
    resume?: () => void;
};

const filename = 'events.json';
const encoder = new TextEncoder();
const arrayOpen = encoder.encode('[');
const arrayClose = encoder.encode(']');

const failureReason = (error: unknown): ContractEventsDownloadFailure => {
    if (error instanceof SnapshotDownloadError) {
        return error.reason;
    }
    if (error instanceof SnapshotSerializationError) {
        return 'serialization';
    }
    return error instanceof ContractEventsFileSizeError ? 'fileSize' : 'storage';
};

export const useContractEventsDownload = () => {
    const {getContractEventsDownloadReader, rootLogger} = useCanisterContext();
    const logger = useMemo(() => rootLogger.createChild('[ContractEventsDownload]'), [rootLogger]);
    const operationRef = useRef<Download>();
    const [state, setState] = useState<DownloadState>({type: 'idle'});

    const dispose = useCallback(
        (file: ContractEventsDownloadFile | undefined) => {
            void file?.dispose().catch(() => logger.warn('Temporary events file cleanup failed'));
        },
        [logger]
    );

    const release = useCallback(
        (logCancellation: boolean) => {
            const operation = operationRef.current;
            operationRef.current = undefined;
            if (operation !== undefined) {
                if (logCancellation && operation.blob === undefined) {
                    logger.log('Cancelled', operation.progress);
                }
                operation.resume?.();
                operation.resume = undefined;
                const {downloadUrl, file, lastSaveAt} = operation;
                operation.blob = undefined;
                const cleanup = () => {
                    if (downloadUrl !== undefined) {
                        window.URL.revokeObjectURL(downloadUrl);
                    }
                    dispose(file);
                };
                // A browser download can keep reading the source after the modal has closed.
                const delay = lastSaveAt === undefined ? 0 : Math.max(0, lastSaveAt + CONTRACT_EVENTS_DOWNLOAD_SAVE_GRACE_MS - Date.now());
                if (delay > 0) {
                    window.setTimeout(cleanup, delay);
                } else {
                    cleanup();
                }
            }
        },
        [dispose, logger]
    );
    useLayoutEffect(() => () => release(false), [release]);
    const cancel = useCallback(() => release(true), [release]);

    const run = useCallback(
        async (operation: Download) => {
            const checkActive = () => {
                if (operationRef.current !== operation) {
                    throw new Error('Events download cancelled');
                }
            };
            const showProgress = () => setState({type: 'downloading', progress: operation.progress});
            showProgress();
            let reader: ContractCanister['getStorageEventsSnapshot'] | undefined;
            const read = safeCall(async (args: StorageEventsSnapshotArgs) => {
                reader ??= await getContractEventsDownloadReader();
                checkActive();
                return reader(args);
            });
            try {
                const file = await openContractEventsDownloadFile();
                if (operationRef.current !== operation) {
                    dispose(file);
                    return;
                }
                operation.file = file;
                await file.append(arrayOpen);
                await downloadContractEventsSnapshot(read, {
                    checkActive,
                    dispose,
                    remainingMemoryBytes: () => (file.type === 'memory' ? CONTRACT_EVENTS_DOWNLOAD_MAX_BYTES - operation.bytes : undefined),
                    setTotal: (total) => {
                        operation.progress = {...operation.progress, total};
                        showProgress();
                    },
                    write: async (bytes, count) => {
                        checkActive();
                        await file.append(bytes);
                        checkActive();
                        operation.bytes += bytes.byteLength;
                        operation.progress = {...operation.progress, completed: operation.progress.completed + count};
                        showProgress();
                        // Give progress and Cancel an opportunity to render between writes.
                        await new Promise<void>((resolve) => window.setTimeout(resolve, 0));
                        checkActive();
                    },
                    waitForRetry: async () => {
                        checkActive();
                        logger.warn('Read failed', operation.progress);
                        await new Promise<void>((resolve) => {
                            operation.resume = resolve;
                            setState({type: 'retry', progress: operation.progress});
                        });
                        checkActive();
                        showProgress();
                    }
                });
                checkActive();
                await file.append(arrayClose);
                checkActive();
                const blob = await file.finish();
                checkActive();
                if (blob.size !== operation.bytes || operation.progress.completed !== operation.progress.total) {
                    throw new Error('Incomplete events file');
                }
                operation.blob = blob;
                logger.log('File ready', {events: operation.progress.completed, bytes: operation.bytes});
                setState({type: 'ready', progress: operation.progress, saveFailed: false});
            } catch (error) {
                if (operationRef.current === operation) {
                    release(false);
                    const reason = failureReason(error);
                    logger.warn('Preparation failed', {reason, ...operation.progress});
                    setState({type: 'failed', reason});
                }
            }
        },
        [dispose, getContractEventsDownloadReader, logger, release]
    );

    const download = useCallback(() => {
        if (operationRef.current !== undefined) {
            return;
        }
        const operation: Download = {
            progress: {completed: 0n},
            // Reserve both brackets, including the closing bracket that is added at completion.
            bytes: arrayOpen.byteLength + arrayClose.byteLength
        };
        operationRef.current = operation;
        void run(operation);
    }, [run]);

    const retry = useCallback(async () => {
        const operation = operationRef.current;
        if (operation?.resume) {
            const resume = operation.resume;
            operation.resume = undefined;
            resume();
        }
    }, []);

    const save = useCallback(() => {
        const operation = operationRef.current;
        if (operation?.blob === undefined) {
            return;
        }
        let saveFailed = false;
        try {
            if (operation.file?.type === 'disk') {
                operation.downloadUrl ??= window.URL.createObjectURL(operation.blob);
                operation.lastSaveAt = Date.now();
                downloadFileFromUrl(operation.downloadUrl, filename);
            } else {
                downloadBlobAsFile(operation.blob, filename);
            }
        } catch {
            saveFailed = true;
            logger.warn('Save failed', {reason: 'browserDownload', events: operation.progress.completed, bytes: operation.bytes});
        }
        setState({type: 'ready', progress: operation.progress, saveFailed});
    }, [logger]);

    return useMemo(() => ({state, download, retry, save, cancel}), [state, download, retry, save, cancel]);
};
