import type {Identity} from '@icp-sdk/core/agent';
import {createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type PropsWithChildren} from 'react';
import {toError} from '../../utils/core/error/toError';
import {authLogger, clearApplicationLogs} from '../logger/logger';
import {AuthService} from './AuthService';

type AuthState = {ready: boolean; identity?: Identity; busy: boolean; session: number};
type Context = AuthState & {login: () => Promise<void>; logout: () => Promise<void>};
const AuthContext = createContext<Context | undefined>(undefined);

export const useAuthContext = () => {
    const context = useContext(AuthContext);
    if (!context) {
        throw new Error('AuthProvider is missing');
    }
    return context;
};

export const AuthProvider = ({children}: PropsWithChildren) => {
    const serviceRef = useRef<AuthService>();
    if (!serviceRef.current) {
        serviceRef.current = new AuthService();
    }
    const service = serviceRef.current;
    const operation = useRef(0);
    const pending = useRef<number>();
    const acceptedIdentity = useRef<Identity>();
    const subscribeAgain = useRef<() => void>(() => {});
    const [state, setState] = useState<AuthState>({ready: false, busy: false, session: 0});

    const invalidateOperation = useCallback(() => {
        ++operation.current;
        pending.current = undefined;
    }, []);

    useEffect(() => {
        let active = true;
        let refreshGeneration = 0;
        let unsubscribe: (() => void) | undefined;
        const refresh = async () => {
            if (pending.current !== undefined) {
                return;
            }
            const current = operation.current;
            const generation = ++refreshGeneration;
            try {
                const status = service.getStatus();
                const previousPrincipal = acceptedIdentity.current?.getPrincipal().toText();
                const currentPrincipal = status.state === 'signed-in' ? status.principal.toText() : undefined;
                if (previousPrincipal && previousPrincipal !== currentPrincipal) {
                    // Drop private providers before a peer session's asynchronous restore completes.
                    acceptedIdentity.current = undefined;
                    clearApplicationLogs();
                    setState((previous) => ({ready: true, busy: false, identity: undefined, session: previous.session + 1}));
                }
                const identity = await service.restore();
                if (active && current === operation.current && generation === refreshGeneration) {
                    if (acceptedIdentity.current !== identity) {
                        clearApplicationLogs();
                    }
                    acceptedIdentity.current = identity;
                    authLogger.log('AuthProvider: current principal', identity?.getPrincipal().toText() ?? 'anonymous');
                    setState((previous) => ({ready: true, busy: false, identity, session: previous.session + (previous.identity !== identity ? 1 : 0)}));
                }
            } catch (error) {
                if (active && current === operation.current && generation === refreshGeneration) {
                    clearApplicationLogs();
                    acceptedIdentity.current = undefined;
                    authLogger.error('AuthProvider: restore failed', toError(error));
                    setState((previous) => ({ready: true, busy: false, session: previous.session + 1}));
                }
            }
        };
        const ensureSubscribed = () => {
            if (!unsubscribe) {
                unsubscribe = service.subscribe(() => void refresh());
            }
        };
        subscribeAgain.current = ensureSubscribed;
        try {
            ensureSubscribed();
            void refresh();
        } catch (error) {
            service.dispose();
            authLogger.error('AuthProvider: client preparation failed', toError(error));
            setState((previous) => ({ready: true, busy: false, session: previous.session + 1}));
        }
        return () => {
            active = false;
            subscribeAgain.current = () => {};
            invalidateOperation();
            unsubscribe?.();
            service.dispose();
        };
    }, [service, invalidateOperation]);

    useEffect(() => {
        if (!state.identity) {
            return;
        }
        const clearExpiredSession = () => {
            ++operation.current;
            pending.current = undefined;
            acceptedIdentity.current = undefined;
            clearApplicationLogs();
            setState((previous) => ({ready: true, busy: false, session: previous.session + 1}));
        };
        const status = service.getStatus();
        if (status.state !== 'signed-in') {
            clearExpiredSession();
            return;
        }
        // SDK status checks expiry when read; this timer only hides private UI at the absolute expiry.
        const timer = window.setTimeout(
            () => {
                if (service.getStatus().state !== 'signed-in') {
                    clearExpiredSession();
                }
            },
            Math.max(0, status.expiresAtMs - Date.now())
        );
        return () => window.clearTimeout(timer);
    }, [service, state.identity]);

    const login = useCallback(async () => {
        if (pending.current !== undefined) {
            return;
        }
        const current = ++operation.current;
        pending.current = current;
        setState((previous) => ({...previous, busy: true}));
        try {
            subscribeAgain.current();
            const identity = await service.login();
            if (current === operation.current) {
                clearApplicationLogs();
                acceptedIdentity.current = identity;
                authLogger.log('AuthProvider: authorized', {principal: identity.getPrincipal().toText()});
                setState((previous) => ({ready: true, busy: false, identity, session: previous.session + 1}));
            }
        } catch (error) {
            if (current === operation.current) {
                authLogger.error('AuthProvider: login failed', toError(error));
                setState((previous) => ({...previous, busy: false}));
            }
        } finally {
            if (pending.current === current) {
                pending.current = undefined;
            }
        }
    }, [service]);

    const logout = useCallback(async () => {
        const current = ++operation.current;
        pending.current = current;
        clearApplicationLogs();
        acceptedIdentity.current = undefined;
        // Remove private providers immediately, before asynchronous auth storage cleanup.
        setState((previous) => ({ready: true, busy: true, session: previous.session + 1}));
        try {
            await service.logout();
            if (current === operation.current) {
                authLogger.log('AuthProvider: logged out');
            }
        } catch (error) {
            if (current === operation.current) {
                authLogger.error('AuthProvider: logout failed', toError(error));
            }
        } finally {
            if (pending.current === current) {
                pending.current = undefined;
                setState((previous) => ({...previous, busy: false}));
            }
        }
    }, [service]);

    const value = useMemo(() => ({...state, login, logout}), [state, login, logout]);
    return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
};
