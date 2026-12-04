import {Tag} from 'antd';
import {i18} from 'frontend/src/i18';
import {PanelHeader} from '../../../widgets/PanelHeader';
import {DefaultButton} from '../../../widgets/button/DefaultButton';
import {ReloadIconButton} from '../../../widgets/button/ReloadIconButton';

type Props = {
    title: string;
    count: number | undefined;
    actions?: {
        bulkLabel: string;
        bulkDisabled: boolean;
        onBulk: () => void;
        refreshDisabled: boolean;
        refreshing: boolean;
        onRefresh: () => void;
    };
};

export const NeuronListHeader = ({title, count, actions}: Props) => {
    const lastWordStart = title.lastIndexOf(' ') + 1;
    const heading =
        count !== undefined && count > 0 ? (
            <>
                {title.slice(0, lastWordStart)}
                <span className="gf-noWrap">
                    {title.slice(lastWordStart)} <Tag className="gf-neuron-list-count">{count}</Tag>
                </span>
            </>
        ) : (
            title
        );

    return (
        <div className="gf-neuron-list-heading">
            <div className="gf-neuron-list-heading__row">
                <PanelHeader title={heading} />
                {actions && (
                    <>
                        <DefaultButton className="gf-neuron-list-heading__bulk" disabled={actions.bulkDisabled} onClick={actions.onBulk}>
                            {actions.bulkLabel}
                        </DefaultButton>
                        <ReloadIconButton
                            className="gf-neuron-list-heading__refresh"
                            aria-label={i18.neurons.refreshNeurons}
                            title={i18.neurons.refreshNeurons}
                            disabled={actions.refreshDisabled}
                            loading={actions.refreshing}
                            onClick={actions.onRefresh}
                        />
                    </>
                )}
            </div>
        </div>
    );
};
