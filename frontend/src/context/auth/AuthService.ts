import {AuthClient, type SessionStatus} from '@icp-sdk/auth/client';
import type {Identity} from '@icp-sdk/core/agent';
import {SESSION_TIME_TO_LIVE_NANOS} from 'frontend/src/constants';
import {getInternetIdentityProvider, IS_LOCAL} from 'frontend/src/utils/ic/constants';

export class AuthService {
    private client: AuthClient | undefined;
    private disconnected = false;
    private operation = 0;

    private getClient(): AuthClient {
        if (!this.client) {
            const identityProvider = getInternetIdentityProvider();
            this.client = new AuthClient({
                ...(identityProvider && {identityProvider}),
                agentOptions: {host: window.location.origin, shouldFetchRootKey: IS_LOCAL},
                transport: 'window',
                prompt: 'login',
                resumable: false,
                disableBrowserActivity: true
            });
        }
        return this.client;
    }

    subscribe(listener: () => void): () => void {
        return this.getClient().subscribe(listener);
    }

    getStatus(): SessionStatus {
        return this.getClient().getStatus();
    }

    async restore(): Promise<Identity | undefined> {
        if (this.disconnected) {
            return undefined;
        }
        const client = this.getClient();
        if (client.getStatus().state !== 'signed-in') {
            return undefined;
        }
        const identity = await client.getIdentity();
        return !this.disconnected && client.getStatus().state === 'signed-in' && !identity.getPrincipal().isAnonymous() ? identity : undefined;
    }

    login(): Promise<Identity> {
        // The client is constructed before Connect becomes available; signIn must run in the click task.
        const current = ++this.operation;
        return this.getClient()
            .signIn({maxTimeToLive: SESSION_TIME_TO_LIVE_NANOS, maxTimeToIdle: SESSION_TIME_TO_LIVE_NANOS})
            .then((identity) => {
                if (identity.getPrincipal().isAnonymous()) {
                    throw new Error('Internet Identity returned an anonymous identity');
                }
                if (current === this.operation) {
                    this.disconnected = false;
                }
                return identity;
            });
    }

    logout(): Promise<void> {
        ++this.operation;
        this.disconnected = true;
        return this.getClient().signOut();
    }

    dispose(): void {
        ++this.operation;
        this.client?.dispose();
        this.client = undefined;
    }
}
