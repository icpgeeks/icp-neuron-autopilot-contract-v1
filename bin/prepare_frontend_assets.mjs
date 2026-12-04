import {readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {brotliCompressSync, brotliDecompressSync, constants, gunzipSync, gzipSync} from 'node:zlib';

const [command, directory, ...extra] = process.argv.slice(2);
if (!['prepare', 'verify'].includes(command) || !directory || extra.length) {
    throw new Error('Usage: node bin/prepare_frontend_assets.mjs <prepare|verify> <frontend-dir>');
}

const compressions = [
    {
        suffix: '.br',
        compress: bytes => brotliCompressSync(bytes, {
            params: {
                [constants.BROTLI_PARAM_QUALITY]: 11,
                [constants.BROTLI_PARAM_LGWIN]: 22
            }
        }),
        decompress: brotliDecompressSync
    },
    {
        suffix: '.gz',
        compress: bytes => gzipSync(bytes, {level: constants.Z_DEFAULT_COMPRESSION}),
        decompress: gunzipSync
    }
];

function filesIn(relativeDirectory = '') {
    return readdirSync(join(directory, relativeDirectory), {withFileTypes: true}).flatMap(entry => {
        const path = join(relativeDirectory, entry.name);
        if (entry.isDirectory()) {
            return filesIn(path);
        }
        if (entry.isFile()) {
            return [path];
        }
        throw new Error(`Expected a regular frontend file: ${path}`);
    });
}

const files = filesIn().sort();
const originals = files.filter(path => /\.(html|js|css)$/.test(path));
if (!originals.includes('index.html')) {
    throw new Error('Missing frontend index.html');
}

const expectedCopies = new Set(originals.flatMap(path => compressions.map(({suffix}) => path + suffix)));
for (const path of files) {
    if (compressions.some(({suffix}) => path.endsWith(suffix)) && !expectedCopies.has(path)) {
        throw new Error(`Unexpected compressed frontend file: ${path}`);
    }
}

for (const path of originals) {
    const bytes = readFileSync(join(directory, path));
    for (const {suffix, compress, decompress} of compressions) {
        const copy = join(directory, path + suffix);
        if (command === 'prepare') {
            writeFileSync(copy, compress(bytes));
        }
        if (!decompress(readFileSync(copy)).equals(bytes)) {
            throw new Error(`Compressed frontend file differs from its original: ${path + suffix}`);
        }
    }
}
