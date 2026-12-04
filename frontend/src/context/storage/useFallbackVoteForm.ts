import {fromNullable, nonNullish} from '@dfinity/utils';
import {getSingleEntryUnion} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useCallback, useMemo} from 'react';
import type {ActivatedStorage, FallbackVote} from 'src/declarations/contract/contract.did';
import {useStorageContext} from './StorageProvider';

export type Vote = 'Yes' | 'No';
export const useFallbackVoteForm = (storage: ActivatedStorage, connectionError: Error | undefined) => {
    const {fallbackCommand: command, fallbackDraft: draft, setFallbackDraft: setDraft, fetching} = useStorageContext();
    const {setFallbackVote, reset} = command;
    const savedVote = getSingleEntryUnion(storage.config.fallback_vote)?.type;
    const value = draft ?? (connectionError ? undefined : savedVote);
    const unchanged = draft === undefined || draft === savedVote;
    const run = fromNullable(storage.run);
    const activeRun = nonNullish(run);
    const disabled = command.busy || fetching || command.unknown || connectionError !== undefined || activeRun || savedVote === undefined;
    const save = useCallback(async () => {
        if (disabled || value === undefined || value === savedVote) {
            return;
        }
        const vote: FallbackVote = value === 'Yes' ? {Yes: null} : {No: null};
        if (await setFallbackVote(vote)) {
            setDraft(undefined);
        }
    }, [disabled, value, savedVote, setFallbackVote, setDraft]);
    const cancel = useCallback(() => {
        setDraft(undefined);
        reset();
    }, [reset, setDraft]);
    const onChange = useCallback(
        (next: Vote) => {
            setDraft(next);
            reset();
        },
        [reset, setDraft]
    );
    return useMemo(
        () => ({value, onChange, cancel, disabled, activeRun, save, unchanged, busy: command.busy, saving: command.saving, error: command.error}),
        [value, onChange, cancel, disabled, activeRun, save, unchanged, command.busy, command.saving, command.error]
    );
};
