import {useStorageContext} from 'frontend/src/context/storage/StorageProvider';
import {useCallback, useMemo, useRef, useState, type MutableRefObject} from 'react';
import type {BulkSelectionAction, SelectionAction, SelectionResult} from './useNeuronSelectionCommand';

export const useNeuronListCommand = (generation: MutableRefObject<number>, version: bigint | undefined, fetching: boolean, refresh: () => Promise<void>) => {
    const {commandInProgress, selectionCommand} = useStorageContext();
    const {submit: sendCommand, submitAll: sendBulkCommand} = selectionCommand;
    const submittingRef = useRef(false);
    const [submitting, setSubmitting] = useState(false);
    const execute = useCallback(
        async (selectionVersion: bigint, send: () => Promise<SelectionResult>): Promise<SelectionResult> => {
            if (submittingRef.current || commandInProgress || fetching || selectionVersion !== version) {
                return {type: 'failed'};
            }
            const request = ++generation.current;
            submittingRef.current = true;
            setSubmitting(true);
            try {
                const result = await send();
                // A new opening waits for the session command and issues its own read.
                if (result.type !== 'tooManyNeurons' && request === generation.current) {
                    const reading = refresh();
                    // A failed command can have taken effect. Reconcile before offering it again.
                    if (result.type === 'failed') {
                        await reading;
                    }
                }
                return result;
            } finally {
                submittingRef.current = false;
                setSubmitting(false);
            }
        },
        [generation, version, fetching, refresh, commandInProgress]
    );
    const submit = useCallback((action: SelectionAction, id: bigint, selectionVersion: bigint) => execute(selectionVersion, () => sendCommand(action, id, selectionVersion)), [execute, sendCommand]);
    const submitAll = useCallback((action: BulkSelectionAction, selectionVersion: bigint) => execute(selectionVersion, () => sendBulkCommand(action, selectionVersion)), [execute, sendBulkCommand]);
    return useMemo(() => ({commandBusy: commandInProgress || submitting, submit, submitAll}), [commandInProgress, submitting, submit, submitAll]);
};
