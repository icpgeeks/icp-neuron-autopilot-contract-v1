import {useCallback, useEffect, useLayoutEffect, useRef} from 'react';
import {matchPath, useLocation} from 'react-router-dom';
import {usePageFocus} from '../../hook/usePageFocus';
import {usePublicStatusContext} from './PublicStatusProvider';
import {useOwnerCycles} from './useOwnerCycles';

export const PublicStatusPreloader = () => {
    const {cycles, refreshPublicStatus} = usePublicStatusContext();
    const {refresh: refreshCycles} = cycles;
    const hasOwnerCycles = useOwnerCycles() !== undefined;
    const previousHasOwnerCycles = useRef(hasOwnerCycles);
    const {pathname} = useLocation();
    const needsCanisterDetails = Boolean(matchPath('/status', pathname) || matchPath('/status/advanced', pathname) || matchPath('/settings', pathname));
    const detailsActive = useRef(needsCanisterDetails);
    const previousPath = useRef<string>();
    useLayoutEffect(() => {
        detailsActive.current = needsCanisterDetails;
    }, [needsCanisterDetails]);
    const refresh = useCallback(() => {
        void refreshPublicStatus(() => detailsActive.current);
    }, [refreshPublicStatus]);
    usePageFocus({onFocus: refresh});
    useEffect(() => {
        window.addEventListener('online', refresh);
        return () => window.removeEventListener('online', refresh);
    }, [refresh]);
    useEffect(() => {
        if (previousHasOwnerCycles.current && !hasOwnerCycles) {
            void refreshCycles();
        }
        previousHasOwnerCycles.current = hasOwnerCycles;
    }, [hasOwnerCycles, refreshCycles]);
    useEffect(() => {
        const previous = previousPath.current;
        previousPath.current = pathname;
        if (previous === undefined || needsCanisterDetails) {
            refresh();
        }
    }, [pathname, needsCanisterDetails, refresh]);
    return null;
};
