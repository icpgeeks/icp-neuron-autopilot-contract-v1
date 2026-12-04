import {fromNullable} from '@dfinity/utils';
import {useAuthContext} from 'frontend/src/context/auth/AuthProvider';
import {useStorageContext} from 'frontend/src/context/storage/StorageProvider';
import {Navigate} from 'react-router-dom';
import {RouteContentWrapper} from '../../skeleton/RouteContentWrapper';
import {RunRenderer} from '../run/RunRenderer';
import {FoundNeuronsPage} from './FoundNeuronsPage';
import {SavedNeuronsPage} from './SavedNeuronsPage';

type NeuronList = 'Connected' | 'Blocked' | 'Found';

export const NeuronsEntryPoint = ({list}: {list: NeuronList}) => {
    return (
        <RouteContentWrapper key={list} childComponentName={`${list} Neurons`}>
            <NeuronsContent list={list} />
        </RouteContentWrapper>
    );
};

const NeuronsContent = ({list}: {list: NeuronList}) => {
    const {identity} = useAuthContext();
    const {state, fetching, refresh} = useStorageContext();
    if (!identity || state.type !== 'available' || state.data.type !== 'Owner') {
        return <Navigate to="/" replace />;
    }
    const storage = state.data.state.state;
    const run = fromNullable(storage.run);
    if (run !== undefined) {
        return <RunRenderer run={run} fetching={fetching} refresh={refresh} />;
    }
    return list === 'Found' ? <FoundNeuronsPage connectedCount={storage.connected_count} /> : <SavedNeuronsPage list={list} blockedCount={storage.blocked_count} />;
};
