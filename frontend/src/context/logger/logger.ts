import {Logger, defaultListener} from '../../utils/logger/Logger';

export const applicationLogger = new Logger('[App]', {
    includeCallerLocation: false
});
applicationLogger.addListener(defaultListener);

export const authLogger = applicationLogger.createChild('[Auth]');
export const apiLogger = applicationLogger.createChild('[API]');
let session = 0;

export const createLogSessionGuard = (isCurrent = () => true) => {
    const currentSession = session;
    return () => currentSession === session && isCurrent();
};

export const clearApplicationLogs = () => {
    // Invalidate old writers before React commits the new authentication tree.
    ++session;
    applicationLogger.clear();
};
