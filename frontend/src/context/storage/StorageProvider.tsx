import {createContext, useContext, useMemo, useState, type PropsWithChildren} from 'react';
import {useNeuronSelectionCommand} from '../neurons/useNeuronSelectionCommand';
import {useSetFallbackVote} from './useSetFallbackVote';
import {useStartRunCommand} from './useStartRunCommand';
import {useStorage} from './useStorage';

const useStorageSession = () => {
    const storage = useStorage();
    const selectionCommand = useNeuronSelectionCommand(storage);
    const fallbackCommand = useSetFallbackVote(storage);
    const startRunCommand = useStartRunCommand(storage);
    const [fallbackDraft, setFallbackDraft] = useState<'Yes' | 'No'>();
    const [activationCodeInput, setActivationCodeInput] = useState('');
    return useMemo(
        () => ({...storage, selectionCommand, fallbackCommand, startRunCommand, fallbackDraft, setFallbackDraft, activationCodeInput, setActivationCodeInput}),
        [storage, selectionCommand, fallbackCommand, startRunCommand, fallbackDraft, activationCodeInput]
    );
};

type Context = ReturnType<typeof useStorageSession>;
const Context = createContext<Context | undefined>(undefined);
export const StorageProvider = ({children}: PropsWithChildren) => {
    const value = useStorageSession();
    return <Context.Provider value={value}>{children}</Context.Provider>;
};
export const useStorageContext = () => {
    const context = useContext(Context);
    if (!context) {
        throw new Error('StorageProvider is missing');
    }
    return context;
};
