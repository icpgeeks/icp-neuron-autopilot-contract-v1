import {fromNullable, nonNullish} from '@dfinity/utils';
import {useICCanisterCallContract} from 'frontend/src/api/contract/useICCallContract';
import {i18} from 'frontend/src/i18';
import {useMemo, useRef, useState} from 'react';
import type {FallbackVote} from 'src/declarations/contract/contract.did';
import {reusePromiseWrapper} from '../../utils/core/promise/reusePromise';
import {useCanisterContext} from '../canister/CanisterProvider';
import type {useStorage} from './useStorage';

export const useSetFallbackVote = (storage: ReturnType<typeof useStorage>) => {
    const {logger} = useCanisterContext();
    const {state, refreshAfterCommand, applyStorageInformation, commandInProgress, setCommandInProgress, fallbackUnknown, markFallbackUnknown, isFallbackUnknown} = storage;
    const pending = useRef(false);
    const [saving, setSaving] = useState(false);
    const {call, feature, responseError, reset} = useICCanisterCallContract('setFallbackVote');
    const setFallbackVote = useMemo(
        () =>
            reusePromiseWrapper(async (fallbackVote: FallbackVote): Promise<boolean> => {
                if (pending.current || commandInProgress || isFallbackUnknown() || state.type !== 'available' || state.data.type !== 'Owner') {
                    return false;
                }
                const run = fromNullable(state.data.state.state.run);
                if (nonNullish(run)) {
                    return false;
                }
                pending.current = true;
                setSaving(true);
                setCommandInProgress(true);
                try {
                    const response = await call([{fallback_vote: fallbackVote}], {
                        logger,
                        logMessagePrefix: 'set_fallback_vote'
                    });
                    // This continuation survives a Settings unmount; the generic call hook's
                    // callbacks do not. Keep the command outcome and recovery read in the session.
                    if ('Ok' in response) {
                        applyStorageInformation(response.Ok.storage_information);
                    } else {
                        if ('Thrown' in response) {
                            markFallbackUnknown();
                        }
                        await refreshAfterCommand();
                    }
                    return 'Ok' in response;
                } finally {
                    pending.current = false;
                    setSaving(false);
                    setCommandInProgress(false);
                }
            }),
        [applyStorageInformation, call, commandInProgress, isFallbackUnknown, logger, markFallbackUnknown, refreshAfterCommand, setCommandInProgress, state]
    );
    const error = !saving && (fallbackUnknown || feature.error.isError || responseError) ? i18.common.error.unableTo : undefined;
    return useMemo(
        () => ({setFallbackVote, reset, busy: commandInProgress || saving, saving, unknown: fallbackUnknown, error}),
        [setFallbackVote, reset, commandInProgress, saving, fallbackUnknown, error]
    );
};
