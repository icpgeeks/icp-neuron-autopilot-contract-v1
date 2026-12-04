import {i18} from 'frontend/src/i18';
import type {ActiveRun} from 'src/declarations/contract/contract.did';
import {getSingleEntryUnion} from '../../../../utils/core/typescript/typescriptAddons';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelHeader} from '../../../widgets/PanelHeader';
import {HomeLoadError} from '../HomeLoadError';
import {RunStepsRenderer} from './RunStepsRenderer';

type Props = {run: ActiveRun; fetching: boolean; refresh: () => Promise<void>};

export const RunRenderer = ({run, fetching, refresh}: Props) => {
    const execution = getSingleEntryUnion(run.execution);
    const step = getSingleEntryUnion(run.step);
    if (!execution || !step) {
        return <HomeLoadError retry={refresh} loading={fetching} />;
    }
    return (
        <PanelCard>
            <PanelHeader title={i18.run.runningAutomation} />
            <RunStepsRenderer step={step} execution={execution} loadResults={run.load_results} actionResults={run.action_results} />
        </PanelCard>
    );
};
