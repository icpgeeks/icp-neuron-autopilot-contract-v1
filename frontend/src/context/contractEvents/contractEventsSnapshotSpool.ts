import type {SnapshotEventRow} from 'src/declarations/contract/contract.did';
import {JSON_COPY_OPTIONS, jsonStringifyStrict} from '../../utils/core/json/json';

const encoder = new TextEncoder();
const eventIdBytes = 8;
export const recordHeaderBytes = eventIdBytes + 4;
const commaByte = ','.charCodeAt(0);

export class SnapshotSerializationError extends Error {}

function encodeEvent({id, time, event}: SnapshotEventRow): Uint8Array<ArrayBuffer> {
    try {
        // Keep the downloaded shape identical to Copy. Stream coordinates are for verification only.
        return encoder.encode(jsonStringifyStrict({id, time, event}, undefined, JSON_COPY_OPTIONS));
    } catch {
        throw new SnapshotSerializationError();
    }
}

export function encodeSpoolPage(rows: Array<SnapshotEventRow>): Uint8Array<ArrayBuffer> {
    const entries = rows.map(encodeEvent);
    const bytes = new Uint8Array(entries.reduce((size, entry) => size + recordHeaderBytes + entry.byteLength, 0));
    const view = new DataView(bytes.buffer);
    let offset = 0;
    for (const [index, entry] of entries.entries()) {
        view.setBigUint64(offset, rows[index].id);
        view.setUint32(offset + eventIdBytes, entry.byteLength);
        bytes.set(entry, offset + recordHeaderBytes);
        offset += recordHeaderBytes + entry.byteLength;
    }
    return bytes;
}

export function encodeDownloadPage(start: bigint, rows: Array<SnapshotEventRow>): Uint8Array<ArrayBuffer> {
    return joinDownloadRows(start, rows.map(encodeEvent));
}

export function joinDownloadRows(start: bigint, entries: Array<Uint8Array<ArrayBuffer>>): Uint8Array<ArrayBuffer> {
    const separatorCount = entries.length - (start === 0n && entries.length > 0 ? 1 : 0);
    const bytes = new Uint8Array(entries.reduce((size, entry) => size + entry.byteLength, separatorCount));
    let offset = 0;
    for (const entry of entries) {
        if (offset !== 0 || start !== 0n) {
            bytes[offset++] = commaByte;
        }
        bytes.set(entry, offset);
        offset += entry.byteLength;
    }
    return bytes;
}

type SpoolHead = {id: bigint; end: number};
export class SnapshotSpoolCursor {
    private offset = 0;
    head?: SpoolHead;

    constructor(private readonly blob: Blob) {}

    async advance(): Promise<void> {
        this.offset = this.head?.end ?? this.offset;
        this.head = undefined;
        if (this.offset < this.blob.size) {
            const header = new DataView(await this.blob.slice(this.offset, this.offset + recordHeaderBytes).arrayBuffer());
            const end = this.offset + recordHeaderBytes + header.getUint32(eventIdBytes);
            if (end > this.blob.size) {
                throw new Error('Incomplete temporary event record');
            }
            this.head = {id: header.getBigUint64(0), end};
        }
    }

    async read(head: SpoolHead): Promise<Uint8Array<ArrayBuffer>> {
        return new Uint8Array(await this.blob.slice(this.offset + recordHeaderBytes, head.end).arrayBuffer());
    }
}
