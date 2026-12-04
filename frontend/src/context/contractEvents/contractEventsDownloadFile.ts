import {CONTRACT_EVENTS_DOWNLOAD_MAX_BYTES, CONTRACT_EVENTS_DOWNLOAD_STALE_FILE_MS} from '../../constants';

export type ContractEventsDownloadFile = {
    type: 'disk' | 'memory';
    append: (chunk: Uint8Array<ArrayBuffer>) => Promise<void>;
    finish: () => Promise<Blob>;
    dispose: () => Promise<void>;
};

export class ContractEventsFileSizeError extends Error {}

const directoryName = 'contract-events-downloads';
const temporaryFileName = /^(\d+)-[a-f0-9-]+$/;

function memoryFile(maxBytes: number): ContractEventsDownloadFile {
    const parts: Array<BlobPart> = [];
    let bytes = 0;
    return {
        type: 'memory',
        append: async (chunk) => {
            if (bytes + chunk.byteLength > maxBytes) {
                throw new ContractEventsFileSizeError();
            }
            parts.push(chunk);
            bytes += chunk.byteLength;
        },
        finish: async () => {
            const blob = new Blob(parts, {type: 'application/json'});
            parts.length = 0;
            return blob;
        },
        dispose: async () => {
            parts.length = 0;
        }
    };
}

function lockName(name: string): string {
    return directoryName + '/' + name;
}

async function cleanAbandonedFiles(directory: FileSystemDirectoryHandle, locks: LockManager): Promise<void> {
    const iterable = directory as FileSystemDirectoryHandle & {keys?: () => AsyncIterableIterator<string>};
    for await (const name of iterable.keys?.() ?? []) {
        const match = temporaryFileName.exec(name);
        if (match && Date.now() - Number(match[1]) >= CONTRACT_EVENTS_DOWNLOAD_STALE_FILE_MS) {
            await locks.request(lockName(name), {ifAvailable: true}, async (lock) => {
                if (lock !== null) {
                    await directory.removeEntry(name).catch(() => {});
                }
            });
        }
    }
}

async function protectFile(locks: LockManager | undefined, name: string): Promise<() => void> {
    if (!locks) {
        return () => {};
    }
    return new Promise((resolve, reject) => {
        void locks.request(lockName(name), () => new Promise<void>((release) => resolve(release))).catch(reject);
    });
}

function diskFile(directory: FileSystemDirectoryHandle, name: string, handle: FileSystemFileHandle, stream: FileSystemWritableFileStream, release: () => void): ContractEventsDownloadFile {
    let pending: Promise<unknown> = Promise.resolve();
    let closed = false;
    return {
        type: 'disk',
        append: (chunk) => {
            const write = pending.then(() => stream.write(chunk));
            pending = write;
            return write;
        },
        finish: () => {
            const file = pending.then(async () => {
                await stream.close();
                closed = true;
                return handle.getFile();
            });
            pending = file;
            return file;
        },
        dispose: async () => {
            try {
                await pending.catch(() => {});
                if (!closed) {
                    await stream.abort().catch(() => {});
                }
                await directory.removeEntry(name);
            } finally {
                release();
            }
        }
    };
}

export async function openContractEventsDownloadFile(maxMemoryBytes = CONTRACT_EVENTS_DOWNLOAD_MAX_BYTES): Promise<ContractEventsDownloadFile> {
    const {storage, locks} = navigator;
    if (typeof storage?.getDirectory !== 'function') {
        return memoryFile(maxMemoryBytes);
    }

    try {
        const root = await storage.getDirectory();
        const directory = await root.getDirectoryHandle(directoryName, {create: true});
        if (locks) {
            void cleanAbandonedFiles(directory, locks).catch(() => {});
        }
        const name = Date.now() + '-' + crypto.randomUUID();
        const release = await protectFile(locks, name);
        try {
            const handle = await directory.getFileHandle(name, {create: true});
            if (typeof handle.createWritable === 'function') {
                return diskFile(directory, name, handle, await handle.createWritable(), release);
            }
            await directory.removeEntry(name);
            release();
            return memoryFile(maxMemoryBytes);
        } catch (error) {
            await directory.removeEntry(name).catch(() => {});
            release();
            throw error;
        }
    } catch (error) {
        if (error instanceof DOMException && (error.name === 'SecurityError' || error.name === 'NotSupportedError')) {
            return memoryFile(maxMemoryBytes);
        }
        throw error;
    }
}
