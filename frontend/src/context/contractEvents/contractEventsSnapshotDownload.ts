import type {SnapshotEventRow, SnapshotEventStream, StorageEventsSnapshot, StorageEventsSnapshotArgs, StorageEventsSnapshotResponse} from 'src/declarations/contract/contract.did';
import {
    CONTRACT_EVENTS_DISK_RECOVERY_MAX_MEMORY_BYTES,
    CONTRACT_EVENTS_DOWNLOAD_MAX_PENDING_PAGES,
    CONTRACT_EVENTS_DOWNLOAD_PAGE_SIZE,
    CONTRACT_EVENTS_DOWNLOAD_PAGES_BEFORE_GROWTH
} from '../../constants';
import {classifyContractEventsDownloadError} from './classifyContractEventsDownloadError';
import {ContractEventsFileSizeError, openContractEventsDownloadFile, type ContractEventsDownloadFile} from './contractEventsDownloadFile';
import {encodeDownloadPage, encodeSpoolPage, joinDownloadRows, recordHeaderBytes, SnapshotSpoolCursor} from './contractEventsSnapshotSpool';

export type SnapshotFailure = 'access' | 'response' | 'replySize' | 'range' | 'evicted' | 'fileSize';

export class SnapshotDownloadError extends Error {
    constructor(readonly reason: SnapshotFailure) {
        super(reason);
    }
}

export type SnapshotReader = (args: StorageEventsSnapshotArgs) => Promise<{Ok: StorageEventsSnapshotResponse} | {Thrown: Error}>;

type Output = {
    checkActive: () => void;
    remainingMemoryBytes: () => number | undefined;
    setTotal: (total: bigint) => void;
    write: (bytes: Uint8Array<ArrayBuffer>, count: bigint) => Promise<void>;
    waitForRetry: () => Promise<void>;
    dispose: (file: ContractEventsDownloadFile) => void;
};
type Response = Exclude<StorageEventsSnapshotResponse, {Err: unknown} | {ReplicaBehind: null}>;
type ReadResult = {type: 'reply'; response: Response} | {type: 'retry'} | {type: 'tooLarge'} | {type: 'failed'; reason: SnapshotFailure};
type PendingPage = {count: bigint; response: Promise<ReadResult>};
type VerifiedPage = {start: bigint; rows: Array<SnapshotEventRow>};

const min = (left: bigint, right: bigint) => (left < right ? left : right);

function requireRange(condition: boolean): asserts condition {
    if (!condition) {
        throw new SnapshotDownloadError('range');
    }
}

function sameId(left: Uint8Array, right: Uint8Array): boolean {
    return left.length === right.length && left.every((byte, index) => byte === right[index]);
}

function snapshotStreams(snapshot: StorageEventsSnapshot): Map<bigint, SnapshotEventStream> {
    requireRange(snapshot.id.length === 32 && snapshot.total_count <= snapshot.version && snapshot.version <= snapshot.next_event_id);
    const streams = new Map<bigint, SnapshotEventStream>();
    let previous = -1n;
    let count = 0n;
    for (const stream of snapshot.streams) {
        requireRange(stream.stream > previous && stream.event_count > 0n && stream.event_count - 1n <= stream.last_event_id && stream.last_event_id < snapshot.next_event_id);
        streams.set(stream.stream, stream);
        previous = stream.stream;
        count += stream.event_count;
    }
    requireRange(count === snapshot.total_count);
    return streams;
}

function validateRow(row: SnapshotEventRow, streams: ReadonlyMap<bigint, SnapshotEventStream>): void {
    const stream = streams.get(row.stream);
    requireRange(
        stream !== undefined &&
            row.position < stream.event_count &&
            row.id >= row.position &&
            (row.position === stream.event_count - 1n ? row.id === stream.last_event_id : row.id < stream.last_event_id)
    );
}

function validateGlobalPage(page: VerifiedPage, count: bigint, streams: ReadonlyMap<bigint, SnapshotEventStream>): void {
    requireRange(BigInt(page.rows.length) === count);
    let previous = -1n;
    for (const [index, row] of page.rows.entries()) {
        validateRow(row, streams);
        requireRange(row.snapshot_position[0] === page.start + BigInt(index) && row.id > previous);
        previous = row.id;
    }
}

function validateStreamPage(rows: Array<SnapshotEventRow>, stream: bigint, start: bigint, count: bigint, streams: ReadonlyMap<bigint, SnapshotEventStream>): void {
    requireRange(BigInt(rows.length) === count);
    let previous = -1n;
    for (const [index, row] of rows.entries()) {
        validateRow(row, streams);
        requireRange(row.stream === stream && row.position === start + BigInt(index) && row.snapshot_position.length === 0 && row.id > previous);
        previous = row.id;
    }
}

async function request(read: SnapshotReader, args: StorageEventsSnapshotArgs): Promise<ReadResult> {
    const result = await read(args);
    if ('Thrown' in result) {
        const reason = classifyContractEventsDownloadError(result.Thrown);
        if (reason === 'retry') {
            return {type: 'retry'};
        }
        return reason === 'replySize' ? {type: 'tooLarge'} : {type: 'failed', reason};
    }
    const response = result.Ok;
    if ('ReplicaBehind' in response) {
        return {type: 'retry'};
    }
    if ('Err' in response) {
        const error = response.Err;
        if ('ResponseTooLarge' in error) {
            return {type: 'tooLarge'};
        }
        if ('NotOwner' in error || 'NotActivated' in error) {
            return {type: 'failed', reason: 'access'};
        }
        return {type: 'failed', reason: 'SnapshotTooLarge' in error ? 'fileSize' : 'range'};
    }
    return {type: 'reply', response};
}

class PageSize {
    private reduced = 0;
    size = CONTRACT_EVENTS_DOWNLOAD_PAGE_SIZE;

    shrink(count: bigint): void {
        if (count <= 1n) {
            throw new SnapshotDownloadError('replySize');
        }
        this.size = count / 2n;
        this.reduced = 0;
    }

    accepted(count: bigint): void {
        if (this.size < CONTRACT_EVENTS_DOWNLOAD_PAGE_SIZE && count <= this.size && ++this.reduced >= CONTRACT_EVENTS_DOWNLOAD_PAGES_BEFORE_GROWTH) {
            this.size = CONTRACT_EVENTS_DOWNLOAD_PAGE_SIZE;
            this.reduced = 0;
        }
    }
}

async function begin(read: SnapshotReader, output: Output, pageSize: PageSize) {
    while (true) {
        output.checkActive();
        const count = pageSize.size;
        const result = await request(read, {Begin: {count}});
        output.checkActive();
        if (result.type === 'retry') {
            await output.waitForRetry();
        } else if (result.type === 'tooLarge') {
            pageSize.shrink(count);
        } else if (result.type === 'failed') {
            throw new SnapshotDownloadError(result.reason);
        } else if (result.type === 'reply') {
            requireRange('Started' in result.response);
            return {count, ...result.response.Started};
        }
    }
}

function evictedStreams(response: Response, snapshot: StorageEventsSnapshot, streams: ReadonlyMap<bigint, SnapshotEventStream>): ReadonlySet<bigint> {
    requireRange('Evicted' in response && sameId(response.Evicted.snapshot_id, snapshot.id));
    const hidden = new Set<bigint>();
    let previous = 0n;
    for (const stream of response.Evicted.streams) {
        requireRange(stream > previous && streams.has(stream));
        hidden.add(stream);
        previous = stream;
    }
    requireRange(hidden.size > 0);
    return hidden;
}

export async function downloadContractEventsSnapshot(read: SnapshotReader, output: Output): Promise<void> {
    const sizing = new PageSize();
    const {snapshot, events, count} = await begin(read, output, sizing);
    const streams = snapshotStreams(snapshot);
    const positions = new Map<bigint, bigint>();
    const pending = new Map<bigint, PendingPage>();
    let written = 0n;
    let lastId = -1n;

    const writeGlobal = async (rows: Array<SnapshotEventRow>, count: bigint) => {
        validateGlobalPage({start: written, rows}, count, streams);
        const next = new Map<bigint, bigint>();
        let previous = lastId;
        for (const row of rows) {
            requireRange(row.id > previous && row.position === (next.get(row.stream) ?? positions.get(row.stream) ?? 0n));
            next.set(row.stream, row.position + 1n);
            previous = row.id;
        }
        if (rows.length > 0) {
            await output.write(encodeDownloadPage(written, rows), count);
        }
        for (const [stream, position] of next) {
            positions.set(stream, position);
        }
        written += count;
        lastId = previous;
        output.checkActive();
    };

    const dispatch = (start: bigint, count: bigint) => pending.set(start, {count, response: request(read, {Page: {snapshot, start, count}})});
    const queue = () => {
        let start = written;
        const maximum = sizing.size === CONTRACT_EVENTS_DOWNLOAD_PAGE_SIZE ? CONTRACT_EVENTS_DOWNLOAD_MAX_PENDING_PAGES : 1;
        while (pending.size < maximum && start < snapshot.total_count) {
            const existing = pending.get(start);
            if (existing) {
                start += existing.count;
                continue;
            }
            let end = min(start + sizing.size, snapshot.total_count);
            for (const queuedStart of pending.keys()) {
                if (queuedStart > start) {
                    end = min(end, queuedStart);
                }
            }
            dispatch(start, end - start);
            start = end;
        }
    };

    output.setTotal(snapshot.total_count);
    await writeGlobal(events, min(count, snapshot.total_count));
    sizing.accepted(count);
    while (written < snapshot.total_count) {
        output.checkActive();
        if (!pending.has(written) && pending.size > 0) {
            // A split at the head keeps later, already requested ranges in the window.
            let end = min(written + sizing.size, snapshot.total_count);
            for (const start of pending.keys()) {
                end = min(end, start);
            }
            dispatch(written, end - written);
        }
        queue();
        const page = pending.get(written);
        requireRange(page !== undefined);
        const result = await page.response;
        output.checkActive();

        if (result.type === 'failed') {
            throw new SnapshotDownloadError(result.reason);
        }
        if (result.type === 'tooLarge') {
            pending.delete(written);
            sizing.shrink(page.count);
            continue;
        }
        if (result.type === 'reply' && 'Page' in result.response) {
            requireRange(sameId(result.response.Page.snapshot_id, snapshot.id));
            const start = written;
            await writeGlobal(result.response.Page.events, page.count);
            pending.delete(start);
            sizing.accepted(page.count);
            continue;
        }

        requireRange(result.type === 'retry' || (result.type === 'reply' && 'Evicted' in result.response));
        // An already dispatched page may have read the old replica before eviction.
        const replies = await Promise.all(Array.from(pending, async ([start, page]) => ({start, count: page.count, result: await page.response})));
        output.checkActive();
        const hidden = new Set<bigint>();
        const ready: Array<VerifiedPage> = [];
        const retries: Array<{start: bigint; count: bigint}> = [];
        for (const {start, count, result} of replies) {
            if (result.type === 'failed') {
                throw new SnapshotDownloadError(result.reason);
            }
            if (result.type === 'retry') {
                retries.push({start, count});
            }
            if (result.type === 'reply') {
                const {response} = result;
                if ('Evicted' in response) {
                    for (const stream of evictedStreams(response, snapshot, streams)) {
                        hidden.add(stream);
                    }
                } else {
                    requireRange('Page' in response && sameId(response.Page.snapshot_id, snapshot.id));
                    const page = {start, rows: response.Page.events};
                    validateGlobalPage(page, count, streams);
                    ready.push(page);
                }
            }
        }
        if (hidden.size > 0) {
            pending.clear();
            await recover(read, output, {snapshot, streams, positions, written, lastId, hidden, ready});
            return;
        }
        await output.waitForRetry();
        output.checkActive();
        for (const {start, count} of retries) {
            dispatch(start, count);
        }
    }
    for (const [stream, bound] of streams) {
        requireRange(positions.get(stream) === bound.event_count);
    }
}

type Recovery = {
    snapshot: StorageEventsSnapshot;
    streams: ReadonlyMap<bigint, SnapshotEventStream>;
    positions: ReadonlyMap<bigint, bigint>;
    written: bigint;
    lastId: bigint;
    hidden: ReadonlySet<bigint>;
    ready: Array<VerifiedPage>;
};

function collectBufferedRows({ready, lastId, positions}: Recovery): Map<bigint, Array<SnapshotEventRow>> {
    ready.sort((left, right) => (left.start < right.start ? -1 : left.start > right.start ? 1 : 0));
    const byStream = new Map<bigint, Array<SnapshotEventRow>>();
    let previous = lastId;
    for (const {rows} of ready) {
        for (const row of rows) {
            const buffer = byStream.get(row.stream) ?? [];
            const prior = buffer.at(-1);
            requireRange(row.id > previous && row.position >= (positions.get(row.stream) ?? 0n) && (prior === undefined || row.position > prior.position));
            previous = row.id;
            buffer.push(row);
            byStream.set(row.stream, buffer);
        }
    }
    ready.length = 0;
    return byStream;
}

async function recover(read: SnapshotReader, output: Output, recovery: Recovery): Promise<void> {
    const {snapshot, streams, positions, hidden} = recovery;
    const buffered = collectBufferedRows(recovery);
    for (const stream of hidden) {
        const start = positions.get(stream) ?? 0n;
        const rows = buffered.get(stream) ?? [];
        if (start + BigInt(rows.length) !== streams.get(stream)?.event_count || rows.some((row, index) => row.position !== start + BigInt(index))) {
            throw new SnapshotDownloadError('evicted');
        }
    }

    // After the global cursor is lost, write surviving pages to temporary streams.
    // The merge keeps only one EventId per stream in memory, plus the output batch.
    const files: Array<ContractEventsDownloadFile> = [];
    const cursors: Array<SnapshotSpoolCursor> = [];
    const remainingJsonBytes = output.remainingMemoryBytes();
    let availableBytes = remainingJsonBytes ?? CONTRACT_EVENTS_DISK_RECOVERY_MAX_MEMORY_BYTES;
    if (availableBytes < 0) {
        throw new ContractEventsFileSizeError();
    }
    try {
        for (const [stream, bound] of streams) {
            let start = positions.get(stream) ?? 0n;
            if (start === bound.event_count) {
                continue;
            }
            // Each remaining row needs at least one JSON byte and one temporary header.
            const maxRecords = min(bound.event_count - start, BigInt(availableBytes));
            const file = await openContractEventsDownloadFile(availableBytes + Number(maxRecords) * recordHeaderBytes);
            files.push(file);
            output.checkActive();
            const rowsAlreadyRead = buffered.get(stream) ?? [];
            buffered.delete(stream);
            let nextBuffered = 0;
            let lastId = recovery.lastId;
            const sizing = new PageSize();
            while (start < bound.event_count) {
                const next = rowsAlreadyRead[nextBuffered];
                let rows: Array<SnapshotEventRow>;
                if (next?.position === start) {
                    const from = nextBuffered++;
                    while (rowsAlreadyRead[nextBuffered]?.position === start + BigInt(nextBuffered - from)) {
                        nextBuffered++;
                    }
                    rows = rowsAlreadyRead.slice(from, nextBuffered);
                } else {
                    requireRange(!hidden.has(stream));
                    const count = min(sizing.size, (next?.position ?? bound.event_count) - start);
                    output.checkActive();
                    const result = await request(read, {Stream: {snapshot, stream, start, count}});
                    output.checkActive();
                    if (result.type === 'retry') {
                        await output.waitForRetry();
                        continue;
                    }
                    if (result.type === 'tooLarge') {
                        sizing.shrink(count);
                        continue;
                    }
                    if (result.type === 'failed') {
                        throw new SnapshotDownloadError(result.reason);
                    }
                    requireRange(result.type === 'reply');
                    const {response} = result;
                    if ('Evicted' in response) {
                        requireRange(evictedStreams(response, snapshot, streams).has(stream));
                        throw new SnapshotDownloadError('evicted');
                    }
                    requireRange('StreamPage' in response && response.StreamPage.stream === stream && sameId(response.StreamPage.snapshot_id, snapshot.id));
                    rows = response.StreamPage.events;
                    validateStreamPage(rows, stream, start, count, streams);
                    sizing.accepted(count);
                }
                for (const row of rows) {
                    requireRange(row.id > lastId);
                    lastId = row.id;
                }
                const chunk = encodeSpoolPage(rows);
                if (remainingJsonBytes !== undefined) {
                    // Begin already wrote the first page. Each recovered row contributes its JSON and one comma.
                    const jsonBytes = chunk.byteLength - rows.length * recordHeaderBytes + rows.length;
                    availableBytes -= jsonBytes;
                } else if (file.type === 'memory') {
                    // A disk-backed download can still fall back to memory for an individual temporary file.
                    availableBytes -= chunk.byteLength;
                }
                if (availableBytes < 0) {
                    throw new ContractEventsFileSizeError();
                }
                output.checkActive();
                await file.append(chunk);
                start += BigInt(rows.length);
            }
            output.checkActive();
            cursors.push(new SnapshotSpoolCursor(await file.finish()));
        }

        let written = recovery.written;
        let lastId = recovery.lastId;
        for (const cursor of cursors) {
            output.checkActive();
            await cursor.advance();
        }
        while (written < snapshot.total_count) {
            const batch: Array<Uint8Array<ArrayBuffer>> = [];
            const count = min(CONTRACT_EVENTS_DOWNLOAD_PAGE_SIZE, snapshot.total_count - written);
            for (let index = 0; index < Number(count); index++) {
                output.checkActive();
                let next: SnapshotSpoolCursor | undefined;
                for (const cursor of cursors) {
                    if (cursor.head && (!next?.head || cursor.head.id < next.head.id)) {
                        next = cursor;
                    }
                }
                const head = next?.head;
                requireRange(next !== undefined && head !== undefined && head.id > lastId);
                batch.push(await next.read(head));
                lastId = head.id;
                await next.advance();
            }
            await output.write(joinDownloadRows(written, batch), count);
            written += count;
        }
        requireRange(cursors.every((cursor) => cursor.head === undefined));
    } finally {
        for (const file of files) {
            output.dispose(file);
        }
    }
}
