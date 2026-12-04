import {AboutEntryPoint} from 'frontend/src/components/pages/about/AboutEntryPoint';
import {HistoryEntryPoint} from 'frontend/src/components/pages/history/HistoryEntryPoint';
import {HomeRenderer} from 'frontend/src/components/pages/home/HomeRenderer';
import {NeuronsEntryPoint} from 'frontend/src/components/pages/home/neurons/NeuronsEntryPoint';
import {SettingsEntryPoint} from 'frontend/src/components/pages/settings/SettingsEntryPoint';
import {CyclesBanner} from 'frontend/src/components/pages/skeleton/banner/CyclesBanner';
import {RouteContentWrapper} from 'frontend/src/components/pages/skeleton/RouteContentWrapper';
import {Toolbar} from 'frontend/src/components/pages/skeleton/toolbar/Toolbar';
import {StatusEntryPoint} from 'frontend/src/components/pages/status/StatusEntryPoint';
import {ErrorBoundaryComponent} from 'frontend/src/components/widgets/ErrorBoundaryComponent';
import {PageLoaderComponent} from 'frontend/src/components/widgets/PageLoaderComponent';
import {NEURON_LIST_PATHS, RUNS_PATH} from 'frontend/src/constants';
import {AgentProvider} from 'frontend/src/context/agent/AgentProvider';
import {AppConfigProvider} from 'frontend/src/context/AppConfigProvider';
import {AuthProvider, useAuthContext} from 'frontend/src/context/auth/AuthProvider';
import {ConnectModalProvider} from 'frontend/src/context/auth/ConnectModalProvider';
import {CanisterProvider, useCanisterContext} from 'frontend/src/context/canister/CanisterProvider';
import {CurrentCanisterIdPreloader} from 'frontend/src/context/canisterId/CurrentCanisterIdPreloader';
import {CurrentCanisterIdProvider, useCurrentCanisterIdContext} from 'frontend/src/context/canisterId/CurrentCanisterIdProvider';
import {HubUpgradePermissionProvider} from 'frontend/src/context/contract/HubUpgradePermissionProvider';
import {FaviconMonitor} from 'frontend/src/context/favicon/FaviconMonitor';
import {applicationLogger, createLogSessionGuard} from 'frontend/src/context/logger/logger';
import {MediaThemeProvider} from 'frontend/src/context/mediaTheme/MediaThemeProvider';
import {useThemeTypeController} from 'frontend/src/context/mediaTheme/useMediaThemeTypeController';
import {PublicStatusPreloader} from 'frontend/src/context/status/PublicStatusPreloader';
import {PublicStatusProvider} from 'frontend/src/context/status/PublicStatusProvider';
import {StorageAutoFetcher} from 'frontend/src/context/storage/StorageAutoFetcher';
import {StoragePreloader} from 'frontend/src/context/storage/StoragePreloader';
import {StorageProvider} from 'frontend/src/context/storage/StorageProvider';
import {useRedirectFromRaw} from 'frontend/src/hook/useRedirectFromRaw';
import {i18} from 'frontend/src/i18';
import {useLayoutEffect, useState} from 'react';
import {Navigate, Route, Routes, useSearchParams} from 'react-router-dom';

export const AppEntryPoint = () => {
    useRedirectFromRaw();
    const {type, setType} = useThemeTypeController('system');
    return (
        <MediaThemeProvider type={type} onTypeChange={setType} darkClassName="gf-dark">
            <FaviconMonitor lightIconFileName="/favicon-64.svg" darkIconFileName="/favicon-64-dark.svg" />
            <AppConfigProvider>
                <AuthProvider>
                    <ConnectModalProvider>
                        <AuthenticatedApp />
                    </ConnectModalProvider>
                </AuthProvider>
            </AppConfigProvider>
        </MediaThemeProvider>
    );
};

const AuthenticatedApp = () => {
    const {ready, session} = useAuthContext();
    if (!ready) {
        return <PageLoaderComponent />;
    }
    return (
        <AgentProvider key={session}>
            <CurrentCanisterIdProvider>
                <CurrentCanisterIdPreloader />
                <CanisterSession />
            </CurrentCanisterIdProvider>
        </AgentProvider>
    );
};

const CanisterSession = () => {
    const {canisterId} = useCurrentCanisterIdContext();
    const canisterKey = canisterId?.toText();
    const [isLogSessionCurrent] = useState(() => createLogSessionGuard());
    useLayoutEffect(() => {
        if (canisterKey === undefined) {
            return;
        }
        return () => {
            // Clear before the next canister records its first event. Auth transitions clear synchronously themselves.
            if (isLogSessionCurrent()) {
                applicationLogger.clear();
            }
        };
    }, [canisterKey, isLogSessionCurrent]);
    return (
        <CanisterProvider key={canisterKey}>
            <PublicStatusProvider>
                <StorageProvider>
                    {canisterId ? (
                        <>
                            <StoragePreloader />
                            <StorageAutoFetcher />
                            <PublicStatusPreloader />
                        </>
                    ) : null}
                    <HubUpgradePermissionProvider>
                        <Layout />
                    </HubUpgradePermissionProvider>
                </StorageProvider>
            </PublicStatusProvider>
        </CanisterProvider>
    );
};

const Layout = () => {
    const {rootLogger} = useCanisterContext();
    const statusPage = (
        <RouteContentWrapper key="status" childComponentName="Status" requireStorageInformation={false}>
            <StatusEntryPoint />
        </RouteContentWrapper>
    );
    return (
        <div className="skStack">
            <div className="skToolbarRow">
                <ErrorBoundaryComponent childComponentName="Toolbar" logger={rootLogger}>
                    <Toolbar />
                </ErrorBoundaryComponent>
            </div>
            <ErrorBoundaryComponent childComponentName="Cycles banner" logger={rootLogger}>
                <CyclesBanner />
            </ErrorBoundaryComponent>
            <div className="skContentRow">
                <Routes>
                    <Route
                        path="/"
                        element={
                            <RouteContentWrapper key="home" childComponentName="Home">
                                <HomeRenderer />
                            </RouteContentWrapper>
                        }
                    />
                    <Route path="/status" element={statusPage} />
                    <Route path="/status/advanced" element={statusPage} />
                    <Route path="/status/*" element={<Navigate to="/status" replace />} />
                    <Route
                        path="/about"
                        element={
                            <RouteContentWrapper key="about" childComponentName="About" requireStorageInformation={false}>
                                <AboutEntryPoint />
                            </RouteContentWrapper>
                        }
                    />
                    <Route
                        path="/settings"
                        element={
                            <RouteContentWrapper key="settings" childComponentName="Settings">
                                <SettingsEntryPoint />
                            </RouteContentWrapper>
                        }
                    />
                    <Route
                        path={RUNS_PATH}
                        element={
                            <RouteContentWrapper key="history" childComponentName="History">
                                <HistoryEntryPoint />
                            </RouteContentWrapper>
                        }
                    />
                    <Route path={NEURON_LIST_PATHS.Connected} element={<NeuronsEntryPoint list="Connected" />} />
                    <Route path={NEURON_LIST_PATHS.Blocked} element={<NeuronsEntryPoint list="Blocked" />} />
                    <Route path={NEURON_LIST_PATHS.Found} element={<NeuronsEntryPoint list="Found" />} />
                    <Route path="/neurons" element={<NeuronListRedirect />} />
                    <Route path="/neurons/connected" element={<Navigate to={NEURON_LIST_PATHS.Connected} replace />} />
                    <Route path="/neurons/found" element={<Navigate to={NEURON_LIST_PATHS.Found} replace />} />
                    <Route path="/neurons/blocked" element={<Navigate to={NEURON_LIST_PATHS.Blocked} replace />} />
                    <Route path="*" element={<Navigate to="/" replace />} />
                </Routes>
            </div>
            <div className="skFooterRow">
                <span className="gf-ant-color-secondary">{i18.footer}</span>
            </div>
        </div>
    );
};

const NeuronListRedirect = () => {
    const [query] = useSearchParams();
    const list = query.has('find') ? 'Found' : query.has('blocked') ? 'Blocked' : 'Connected';
    return <Navigate to={NEURON_LIST_PATHS[list]} replace />;
};
