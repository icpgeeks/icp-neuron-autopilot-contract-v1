import type {ReactNode} from 'react';
import type {Feature} from '../../utils/core/feature/feature';
import {LoadingAndFailedToLoadValueWrapper} from './alert/LoadingAndFailedToLoadValueWrapper';

type Props<T> = {
    request: {data: T | undefined; feature: Feature; refresh: () => Promise<void>};
    children: (data: T) => ReactNode;
};

export function RemoteValue<T>({request, children}: Props<T>) {
    const {data, feature, refresh} = request;
    return (
        <LoadingAndFailedToLoadValueWrapper loaded={feature.status.loaded} isError={feature.error.isError || data === undefined} inProgress={feature.status.inProgress} action={refresh}>
            {data === undefined ? undefined : children(data)}
        </LoadingAndFailedToLoadValueWrapper>
    );
}
