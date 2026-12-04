import {fromNullable} from '@dfinity/utils';
import {Flex, List, theme} from 'antd';
import {FOUND_NEURONS_PAGE_SIZE, NEURON_LIST_PATHS} from 'frontend/src/constants';
import {useFoundNeurons} from 'frontend/src/context/neurons/useFoundNeurons';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {useState} from 'react';
import {Link} from 'react-router-dom';
import type {NeuronInformation} from 'src/declarations/contract/contract.did';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelLoadingComponent} from '../../../widgets/PanelLoadingComponent';
import {RequestError} from '../../../widgets/alert/RequestError';
import {DefaultButton} from '../../../widgets/button/DefaultButton';
import {PrimaryButton} from '../../../widgets/button/PrimaryButton';
import {DEFAULT_PAGINATION_CONFIG} from '../../../widgets/pagination/paginationUtils';
import {spinLoading} from '../../../widgets/spinUtils';
import {DataEmptyStub} from '../../../widgets/stub/DataEmptyStub';
import {FollowingCoverageAlert} from './FollowingCoverageAlert';
import {NeuronListHeader} from './NeuronListHeader';
import {NeuronListItem} from './NeuronListItem';
import {NeuronSelectionModal} from './NeuronSelectionModal';

type Selection = {action: 'Connect' | 'Block'; id: bigint; selectionVersion: bigint};

export const FoundNeuronsPage = ({connectedCount}: {connectedCount: bigint}) => {
    const {token} = theme.useToken();
    const {result, fetching, error, refresh, commandBusy, submit, submitAll} = useFoundNeurons();
    const [selection, setSelection] = useState<Selection>();
    const [allSelection, setAllSelection] = useState<typeof result>();
    const allNeuronId = allSelection?.neurons.length === 1 ? allSelection.neurons[0]?.id : undefined;
    const disabled = commandBusy || fetching;
    const allStale =
        !!allSelection &&
        !!result &&
        allSelection !== result &&
        (allSelection.selectionVersion !== result.selectionVersion ||
            allSelection.neurons.length !== result.neurons.length ||
            allSelection.neurons.some((neuron, index) => neuron.id !== result.neurons[index]?.id));
    const panel = (
        <PanelCard>
            <Flex vertical gap={16}>
                <NeuronListHeader
                    title={i18.neurons.foundNeurons}
                    count={error ? undefined : result?.neurons.length}
                    actions={
                        error
                            ? undefined
                            : {
                                  bulkLabel: i18.neurons.connectAll,
                                  bulkDisabled: disabled || !result?.neurons.length,
                                  onBulk: () => setAllSelection(result),
                                  refreshDisabled: disabled,
                                  refreshing: fetching,
                                  onRefresh: () => void refresh()
                              }
                    }
                />
                {error ? (
                    <RequestError message={error.message} retry={refresh} disabled={disabled} loading={fetching} />
                ) : !result ? (
                    <PanelLoadingComponent />
                ) : result.neurons.length === 0 ? (
                    <DataEmptyStub description={i18.neurons.noFoundNeurons} />
                ) : (
                    <List<NeuronInformation>
                        key={result.request}
                        size="small"
                        rowKey={(neuron) => neuron.id.toString()}
                        dataSource={result.neurons}
                        loading={spinLoading(fetching)}
                        pagination={{...DEFAULT_PAGINATION_CONFIG, pageSize: FOUND_NEURONS_PAGE_SIZE, disabled}}
                        renderItem={(neuron) => (
                            <List.Item>
                                <Flex vertical gap={8} className="gf-width-100">
                                    <NeuronListItem
                                        record={neuron}
                                        actions={
                                            <Flex wrap gap={8}>
                                                <PrimaryButton disabled={disabled} onClick={() => setSelection({action: 'Connect', id: neuron.id, selectionVersion: result.selectionVersion})}>
                                                    {i18.neurons.connect}
                                                </PrimaryButton>
                                                <DefaultButton disabled={disabled} onClick={() => setSelection({action: 'Block', id: neuron.id, selectionVersion: result.selectionVersion})}>
                                                    {i18.neurons.block}
                                                </DefaultButton>
                                            </Flex>
                                        }
                                    />
                                    {fromNullable(neuron.has_uncovered_following_topics) === true ? <FollowingCoverageAlert /> : null}
                                </Flex>
                            </List.Item>
                        )}
                    />
                )}
            </Flex>
            {selection && (
                <NeuronSelectionModal
                    target={{neuronId: selection.id}}
                    actionLabel={selection.action === 'Connect' ? i18.neurons.connect : i18.neurons.block}
                    confirmation={selection.action === 'Connect' ? i18.neurons.connectConfirmation : i18.neurons.blockConfirmation}
                    warning={selection.action === 'Block' ? i18.neurons.blockWarning : undefined}
                    busy={commandBusy}
                    disabled={fetching || !result || !result.neurons.some((neuron) => neuron.id === selection.id)}
                    stale={!!result && selection.selectionVersion !== result.selectionVersion}
                    onConfirm={() => submit(selection.action, selection.id, selection.selectionVersion)}
                    onClose={() => setSelection(undefined)}
                />
            )}
            {allSelection && (
                <NeuronSelectionModal
                    target={allNeuronId === undefined ? {count: allSelection.neurons.length} : {neuronId: allNeuronId}}
                    actionLabel={allNeuronId === undefined ? i18.neurons.connectAll : i18.neurons.connect}
                    confirmation={allNeuronId === undefined ? i18.neurons.connectAllConfirmation : i18.neurons.connectConfirmation}
                    busy={commandBusy}
                    disabled={fetching || !result}
                    stale={allStale}
                    onConfirm={() => submitAll({type: 'ConnectAll', neuronIds: allSelection.neurons.map((neuron) => neuron.id)}, allSelection.selectionVersion)}
                    onClose={() => setAllSelection(undefined)}
                />
            )}
        </PanelCard>
    );
    return (
        <Flex vertical gap={16} align="stretch">
            {panel}
            <div style={{paddingInline: token.paddingLG}}>
                <Link to={NEURON_LIST_PATHS.Connected} className="gf-underline">
                    {i18.neurons.viewConnectedNeurons(formatInteger(connectedCount))}
                </Link>
            </div>
        </Flex>
    );
};
