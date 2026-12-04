import {CheckCircleOutlined, CloseCircleOutlined, ExclamationCircleOutlined} from '@ant-design/icons';
import {fromNullable, nonNullish} from '@dfinity/utils';
import {Flex} from 'antd';
import {i18} from 'frontend/src/i18';
import type {ActionResultSummary, DataLoadProgress, RulesLoadState, RunActionResults, RunExecution, RunLoadResults, RunPartOutcome, RunStep} from 'src/declarations/contract/contract.did';
import {formatInteger} from '../../../../utils/core/number/format';
import {remainingCount} from '../../../../utils/core/number/transform';
import {assertNever, getSingleEntryUnion, type TransformUnion} from '../../../../utils/core/typescript/typescriptAddons';
import {LoadingIconWithProgress} from '../../../widgets/LoadingIconWithProgress';
import {ErrorAlert} from '../../../widgets/alert/ErrorAlert';

type Step = TransformUnion<RunStep>;
type Props = {step: Step; execution: TransformUnion<RunExecution>; loadResults: RunLoadResults; actionResults: RunActionResults};
type Item = {step: Step['type']; title: string; outcome?: RunPartOutcome};

const ICON_SIZE = 14;
const STEP_GAP = 20;
const STEP_MARGIN_TOP = 18;
const STEP_LABEL_GAP = 18;

export const RunStepsRenderer = ({step, execution, loadResults, actionResults}: Props) => {
    const items: Array<Item> = [
        {step: 'FindProposals', title: i18.run.findProposals, outcome: loadOutcome(loadResults.proposals)},
        {step: 'PrepareActions', title: i18.run.prepareActions, outcome: {Success: null}},
        {step: 'CastFallbackVotes', title: i18.run.castFallbackVotes, outcome: actionOutcome(actionResults.voting)},
        {step: 'FindNeurons', title: i18.run.findNeurons, outcome: loadOutcome(loadResults.neurons)},
        {step: 'LoadVotingPowerRules', title: i18.run.loadVotingPowerRules, outcome: rulesOutcome(loadResults.voting_power_rules)},
        {step: 'ConfirmFollowing', title: i18.run.confirmFollowing, outcome: actionOutcome(actionResults.refresh)},
        {step: 'SaveReport', title: i18.run.saveReport}
    ];
    const current = items.findIndex((item) => item.step === step.type);
    const counter = stepCounter(step);
    return (
        <Flex vertical gap={STEP_GAP} style={{marginTop: STEP_MARGIN_TOP}} role="list" aria-label={i18.run.automationProgress}>
            {items.map((item, index) => {
                const active = index === current;
                const outcome = index < current ? item.outcome : undefined;
                return (
                    <Flex key={item.step} gap={STEP_LABEL_GAP} align="flex-start" role="listitem" style={{color: !active && !outcome ? 'var(--ant-color-text-description)' : undefined}}>
                        <span style={{display: 'inline-flex', alignItems: 'center', height: 22, flexShrink: 0}}>
                            <StepIcon active={active} outcome={outcome} />
                        </span>
                        <div style={{minWidth: 0}}>
                            <span>{item.title}</span>
                            {active && counter ? <span className="gf-ant-color-secondary gf-font-size-small"> {counter}</span> : null}
                            {active && execution.type === 'WaitingRetry' ? (
                                <div style={{marginTop: 8}}>
                                    <ErrorAlert message={i18.common.error.processingError} />
                                </div>
                            ) : null}
                        </div>
                    </Flex>
                );
            })}
        </Flex>
    );
};

const StepIcon = ({active, outcome}: {active: boolean; outcome?: RunPartOutcome}) => {
    if (active) {
        return (
            <span role="img" aria-label={i18.run.running} style={{flexShrink: 0}}>
                <LoadingIconWithProgress size={ICON_SIZE} strokeWidth={10} />
            </span>
        );
    }
    const result = outcome && getSingleEntryUnion(outcome);
    switch (result?.type) {
        case 'Success':
            return <CheckCircleOutlined aria-label={i18.run.success} style={{fontSize: ICON_SIZE, color: 'green', flexShrink: 0}} />;
        case 'PartialSuccess':
            return <ExclamationCircleOutlined aria-label={i18.run.partialSuccess} style={{fontSize: ICON_SIZE, color: 'var(--ant-color-warning)', flexShrink: 0}} />;
        case 'Failed':
            return <CloseCircleOutlined aria-label={i18.run.failed} style={{fontSize: ICON_SIZE, color: 'var(--ant-color-error)', flexShrink: 0}} />;
        case undefined:
            return (
                <span role="img" aria-label={i18.run.notStarted} style={{width: ICON_SIZE, height: ICON_SIZE, borderRadius: ICON_SIZE, border: '1px solid var(--ant-color-border)', flexShrink: 0}} />
            );
        default:
            return assertNever(result);
    }
};

const stepCounter = (step: Step): string | undefined => {
    switch (step.type) {
        case 'FindNeurons':
        case 'FindProposals':
            return step.state.loaded > 0n ? i18.run.loadedProgress(formatInteger(step.state.loaded)) : undefined;
        case 'CastFallbackVotes': {
            const left = remainingCount(step.state.total, step.state.processed);
            return left > 0n ? i18.run.votesLeft(formatInteger(left)) : undefined;
        }
        case 'ConfirmFollowing': {
            const progress = fromNullable(step.state);
            if (!nonNullish(progress)) {
                return undefined;
            }
            const left = remainingCount(progress.total, progress.processed);
            return left > 0n ? i18.run.neuronsLeft(formatInteger(left)) : undefined;
        }
        case 'LoadVotingPowerRules':
        case 'PrepareActions':
        case 'SaveReport':
            return undefined;
        default:
            return assertNever(step);
    }
};

const loadOutcome = (progress: DataLoadProgress): RunPartOutcome | undefined => {
    const state = getSingleEntryUnion(progress.state);
    switch (state?.type) {
        case 'Complete':
            return {Success: null};
        case 'Incomplete':
            return progress.loaded > 0n ? {PartialSuccess: null} : {Failed: null};
        case 'NotStarted':
        case 'Loading':
        case undefined:
            return undefined;
        default:
            return assertNever(state);
    }
};

const rulesOutcome = (rules: RulesLoadState): RunPartOutcome | undefined => {
    const state = getSingleEntryUnion(rules);
    switch (state?.type) {
        case 'Loaded':
        case 'NotRequired':
            return {Success: null};
        case 'Unavailable':
            return {Failed: null};
        case 'NotStarted':
        case 'Loading':
        case undefined:
            return undefined;
        default:
            return assertNever(state);
    }
};

const actionOutcome = (summary: ActionResultSummary): RunPartOutcome | undefined => {
    const state = getSingleEntryUnion(summary.state);
    return state?.type === 'Finished' ? state.state : undefined;
};
