import {fromNullable} from '@dfinity/utils';
import {Flex, List, theme} from 'antd';
import {NEURON_LIST_PATHS, SAVED_NEURONS_PAGE_SIZE} from 'frontend/src/constants';
import {useSavedNeurons, type SavedNeuronRow} from 'frontend/src/context/neurons/useSavedNeurons';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {useState, type ReactNode} from 'react';
import {Link} from 'react-router-dom';
import {PanelCard} from '../../../widgets/PanelCard';
import {PanelLoadingComponent} from '../../../widgets/PanelLoadingComponent';
import {AlertActionButton} from '../../../widgets/alert/AlertActionButton';
import {ErrorAlert} from '../../../widgets/alert/ErrorAlert';
import {ErrorAlertWithAction} from '../../../widgets/alert/ErrorAlertWithAction';
import {RequestError} from '../../../widgets/alert/RequestError';
import {DefaultButton} from '../../../widgets/button/DefaultButton';
import {DEFAULT_PAGINATION_CONFIG} from '../../../widgets/pagination/paginationUtils';
import {spinLoading} from '../../../widgets/spinUtils';
import {DataEmptyStub} from '../../../widgets/stub/DataEmptyStub';
import {FollowingCoverageAlert} from './FollowingCoverageAlert';
import {NeuronListHeader} from './NeuronListHeader';
import {NeuronListItem} from './NeuronListItem';
import {NeuronSelectionModal} from './NeuronSelectionModal';

type Selection = {id: bigint; selectionVersion: bigint};
type AllSelection = {count: number; neuronId: bigint | undefined; selectionVersion: bigint};

export const SavedNeuronsPage = ({list, blockedCount}: {list: 'Connected' | 'Blocked'; blockedCount: bigint}) => {
    const {token} = theme.useToken();
    const {page, fetching, error, refresh, selectPage, retryRows, commandBusy, submit, submitAll} = useSavedNeurons(list);
    const [selection, setSelection] = useState<Selection>();
    const [allSelection, setAllSelection] = useState<AllSelection>();
    const [retryingId, setRetryingId] = useState<bigint>();
    const connected = list === 'Connected';
    const disabled = fetching || commandBusy;
    const soleNeuronId = page?.total === 1 ? page.rows[0]?.id : undefined;
    const allNeuronId = allSelection?.neuronId;
    const singleActionLabel = connected ? i18.neurons.disconnect : i18.neurons.unblock;
    const bulkActionLabel = connected ? i18.neurons.disconnectAll : i18.neurons.unblockAll;
    const singleConfirmation = connected ? i18.neurons.disconnectConfirmation : i18.neurons.unblockConfirmation;
    const pluralConfirmation = connected ? i18.neurons.disconnectAllConfirmation : i18.neurons.unblockAllConfirmation;
    const unblockAllWarning = allNeuronId === undefined ? i18.neurons.unblockAllWarning : i18.neurons.unblockWarning;
    const retry = async (id: bigint) => {
        setRetryingId(id);
        try {
            await retryRows();
        } finally {
            setRetryingId(undefined);
        }
    };
    return (
        <Flex vertical gap={16} align="stretch">
            <PanelCard>
                <Flex vertical gap={16}>
                    <NeuronListHeader
                        title={connected ? i18.neurons.connectedNeurons : i18.neurons.blockedNeurons}
                        count={error ? undefined : page?.total}
                        actions={
                            error
                                ? undefined
                                : {
                                      bulkLabel: bulkActionLabel,
                                      bulkDisabled: disabled || !page?.total,
                                      onBulk: () => {
                                          if (page?.total) {
                                              setAllSelection({count: page.total, neuronId: soleNeuronId, selectionVersion: page.selectionVersion});
                                          }
                                      },
                                      refreshDisabled: disabled,
                                      refreshing: fetching && retryingId === undefined,
                                      onRefresh: () => void selectPage(1)
                                  }
                        }
                    />
                    {error ? (
                        <RequestError message={i18.common.error.unableTo} retry={refresh} disabled={disabled} loading={fetching} />
                    ) : !page ? (
                        <PanelLoadingComponent message={i18.neurons.loadingNeurons} />
                    ) : page.rows.length === 0 ? (
                        <DataEmptyStub description={connected ? i18.neurons.noConnectedNeurons : i18.neurons.noBlockedNeurons} />
                    ) : (
                        <List<SavedNeuronRow>
                            size="small"
                            rowKey={(row) => row.id.toString()}
                            dataSource={page.rows}
                            loading={spinLoading(fetching)}
                            pagination={{
                                ...DEFAULT_PAGINATION_CONFIG,
                                current: page.current,
                                pageSize: SAVED_NEURONS_PAGE_SIZE,
                                total: page.total,
                                disabled,
                                onChange: (current) => void selectPage(current)
                            }}
                            renderItem={(row) => (
                                <List.Item>
                                    <Flex vertical gap={8} className="gf-width-100">
                                        <SavedNeuronSummary
                                            row={row}
                                            actions={
                                                <DefaultButton disabled={disabled} onClick={() => setSelection({id: row.id, selectionVersion: page.selectionVersion})}>
                                                    {connected ? i18.neurons.disconnect : i18.neurons.unblock}
                                                </DefaultButton>
                                            }
                                        />
                                        {row.type === 'noDirectAccess' ? (
                                            <ErrorAlert message={i18.neurons.noDirectAccess} />
                                        ) : row.type === 'readFailed' ? (
                                            <ErrorAlertWithAction
                                                message={i18.common.error.unableTo}
                                                action={<AlertActionButton compact disabled={disabled} loading={retryingId === row.id} onClick={() => void retry(row.id)} />}
                                            />
                                        ) : connected && fromNullable(row.neuron.has_uncovered_following_topics) === true ? (
                                            <FollowingCoverageAlert />
                                        ) : null}
                                    </Flex>
                                </List.Item>
                            )}
                        />
                    )}
                </Flex>
                {selection && (
                    <NeuronSelectionModal
                        target={{neuronId: selection.id}}
                        actionLabel={singleActionLabel}
                        confirmation={singleConfirmation}
                        warning={connected ? undefined : i18.neurons.unblockWarning}
                        busy={commandBusy}
                        disabled={fetching || !page}
                        stale={!!page && page.selectionVersion !== selection.selectionVersion}
                        onConfirm={() => submit(connected ? 'Disconnect' : 'Unblock', selection.id, selection.selectionVersion)}
                        onClose={() => setSelection(undefined)}
                    />
                )}
                {allSelection && (
                    <NeuronSelectionModal
                        target={allNeuronId === undefined ? {count: allSelection.count} : {neuronId: allNeuronId}}
                        actionLabel={allNeuronId === undefined ? bulkActionLabel : singleActionLabel}
                        confirmation={allNeuronId === undefined ? pluralConfirmation : singleConfirmation}
                        warning={connected ? undefined : unblockAllWarning}
                        busy={commandBusy}
                        disabled={fetching || !page}
                        stale={!!page && (allSelection.selectionVersion !== page.selectionVersion || allSelection.count !== page.total)}
                        onConfirm={() => submitAll({type: connected ? 'DisconnectAll' : 'UnblockAll'}, allSelection.selectionVersion)}
                        onClose={() => setAllSelection(undefined)}
                    />
                )}
            </PanelCard>
            <div style={{paddingInline: token.paddingLG}}>
                <Link to={connected ? NEURON_LIST_PATHS.Blocked : NEURON_LIST_PATHS.Found} className="gf-underline">
                    {connected ? i18.neurons.viewBlockedNeurons(formatInteger(blockedCount)) : i18.neurons.viewFoundNeurons}
                </Link>
            </div>
        </Flex>
    );
};

const SavedNeuronSummary = ({row, actions}: {row: SavedNeuronRow; actions: ReactNode}) => {
    if (row.type !== 'readFailed' && row.neuron) {
        return <NeuronListItem record={row.neuron} actions={actions} />;
    }
    return <NeuronListItem id={row.id} info={row.type === 'noDirectAccess' ? row.info : undefined} actions={actions} />;
};
