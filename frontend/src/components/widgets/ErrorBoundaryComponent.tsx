import {WarningOutlined} from '@ant-design/icons';
import {i18} from 'frontend/src/i18';
import {useCallback, type ErrorInfo, type PropsWithChildren} from 'react';
import {ErrorBoundary, type FallbackProps} from 'react-error-boundary';
import {toError} from '../../utils/core/error/toError';
import type {Logger} from '../../utils/logger/Logger';
import {DefaultButton} from './button/DefaultButton';

const ErrorFallback = ({resetErrorBoundary}: FallbackProps) => (
    <div>
        <DefaultButton onClick={resetErrorBoundary} icon={<WarningOutlined />}>
            {i18.common.renderingError}
        </DefaultButton>
    </div>
);

export const ErrorBoundaryComponent = ({children, childComponentName, logger}: PropsWithChildren<{childComponentName: string; logger: Logger}>) => {
    const onError = useCallback(
        (error: Error, info: ErrorInfo) => {
            logger.error(`ErrorBoundaryComponent[${childComponentName}]:`, {info}, toError(error));
        },
        [childComponentName, logger]
    );
    return (
        <ErrorBoundary FallbackComponent={ErrorFallback} onError={onError}>
            {children}
        </ErrorBoundary>
    );
};
