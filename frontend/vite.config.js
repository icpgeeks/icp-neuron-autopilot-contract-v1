import react from '@vitejs/plugin-react';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {defineConfig, loadEnv} from 'vite';
import {nodePolyfills} from 'vite-plugin-node-polyfills';

const frontendDirectory = path.dirname(fileURLToPath(import.meta.url));
const projectDirectory = path.resolve(frontendDirectory, '..');
const escapeHtml = (value) => value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;').replaceAll("'", '&#39;');

function metadataForMode(mode) {
    const defaults = loadEnv('production', projectDirectory, 'VITE_OG_');
    const overrides = loadEnv(mode, projectDirectory, 'VITE_OG_');
    return {
        'import.meta.env.VITE_OG_TITLE': JSON.stringify(escapeHtml(overrides.VITE_OG_TITLE ?? defaults.VITE_OG_TITLE)),
        'import.meta.env.VITE_OG_DESCRIPTION': JSON.stringify(escapeHtml(overrides.VITE_OG_DESCRIPTION ?? defaults.VITE_OG_DESCRIPTION))
    };
}

export default defineConfig(({mode}) => ({
    define: metadataForMode(mode),
    build: {
        target: 'es2020',
        outDir: process.env.CONTRACT_ASSETS_DIR ?? path.resolve(frontendDirectory, '../release/frontend'),
        emptyOutDir: true,
        sourcemap: false,
        assetsInlineLimit: 4096,
        license: {fileName: 'licenses.txt'}
    },
    envDir: projectDirectory,
    server: {
        host: '127.0.0.1',
        port: Number(process.env.LOCAL_FRONTEND_PORT ?? 3108),
        strictPort: true,
        proxy: {
            '/api': {target: process.env.LOCAL_REPLICA_API_URL ?? 'http://127.0.0.1:8086', changeOrigin: true}
        }
    },
    plugins: [
        react(),
        nodePolyfills(),
        {
            name: 'local-canister-id',
            configureServer(server) {
                server.middlewares.use('/get_canister_id', (_request, response) => {
                    const id = process.env.LOCAL_CONTRACT_CANISTER_ID;
                    response.statusCode = id ? 200 : 503;
                    response.setHeader('Content-Type', 'text/plain');
                    response.end(id ?? 'Local contract is not installed');
                });
            }
        }
    ],
    resolve: {
        alias: {
            frontend: frontendDirectory,
            'src/declarations': path.resolve(frontendDirectory, '../src/declarations')
        }
    }
}));
