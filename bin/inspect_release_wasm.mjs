import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';

const WASM_HEADER = Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]);
const PUBLIC_SERVICE = 'icp:public candid:service';
const PRIVATE_SERVICE = 'icp:private candid:service';
const CUSTOM_SECTION = 0;
const EXPORT_SECTION = 7;

class Reader {
    constructor(bytes) {
        this.bytes = bytes;
        this.position = 0;
    }

    take(size) {
        const end = this.position + size;
        if (!Number.isSafeInteger(size) || size < 0 || end > this.bytes.length) {
            throw new Error('Truncated WASM section');
        }
        const value = this.bytes.subarray(this.position, end);
        this.position = end;
        return value;
    }

    byte() {
        return this.take(1)[0];
    }

    unsigned() {
        let result = 0;
        for (let shift = 0; shift <= 28; shift += 7) {
            const value = this.byte();
            result += (value & 127) * 2 ** shift;
            if (result > 0xffffffff) throw new Error('Invalid WASM integer');
            if (!(value & 128)) return result;
        }
        throw new Error('Invalid WASM integer');
    }

    name() {
        return this.take(this.unsigned()).toString('utf8');
    }

    remaining() {
        return this.bytes.length - this.position;
    }
}

function inspect(wasm, candid) {
    const reader = new Reader(wasm);
    if (!reader.take(WASM_HEADER.length).equals(WASM_HEADER)) throw new Error('Invalid WASM header');
    const services = [];
    const exports = new Set();
    while (reader.remaining()) {
        const sectionId = reader.byte();
        const section = new Reader(reader.take(reader.unsigned()));
        if (sectionId === CUSTOM_SECTION) {
            const name = section.name();
            if (name === PRIVATE_SERVICE) throw new Error('Private Candid metadata is not a public release');
            if (name === PUBLIC_SERVICE) services.push(section.take(section.remaining()));
        } else if (sectionId === EXPORT_SECTION) {
            for (let count = section.unsigned(); count > 0; count--) {
                const name = section.name();
                const kind = section.byte();
                section.unsigned();
                if (kind > 4 || exports.has(name)) throw new Error('Invalid WASM export section');
                exports.add(name);
            }
            if (section.remaining()) throw new Error('Invalid WASM export section');
        }
    }
    if (services.length !== 1 || !services[0].equals(candid) || !candid.length) {
        throw new Error('Public Candid metadata differs from generated Candid');
    }
    if ([...exports].some(name => name.startsWith('canister_update diagnostic_') ||
        name.startsWith('canister_query diagnostic_')) || /\bdiagnostic_[A-Za-z0-9_]+\s*:/.test(candid.toString('utf8'))) {
        throw new Error('Diagnostic API appeared in the release artifact');
    }
    return [...exports].sort();
}

const [wasmPath, candidPath, receiptPath, ...command] = process.argv.slice(2);
if (!wasmPath || !candidPath || !receiptPath || !command.length) {
    throw new Error('Expected WASM, Candid, receipt and metadata command');
}
const wasm = readFileSync(wasmPath);
const candid = readFileSync(candidPath);
const exports = inspect(wasm, candid);
const digest = bytes => createHash('sha256').update(bytes).digest('hex');
writeFileSync(receiptPath, JSON.stringify({
    section: PUBLIC_SERVICE,
    raw_wasm_sha256: digest(wasm),
    candid_sha256: digest(candid),
    command,
    exports,
}, null, 2) + '\n');
