// @vitest-environment jsdom
import {act, createElement, useLayoutEffect} from 'react';
import {createRoot, type Root} from 'react-dom/client';
import type {StorageInformation} from 'src/declarations/contract/contract.did';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import {useNeuronSelectionCommand} from '../neurons/useNeuronSelectionCommand';
import {useStartRunCommand} from './useStartRunCommand';

const actors = vi.hoisted(() => ({
    connect: vi.fn(),
    start: {
        call: vi.fn(),
        feature: {status: {inProgress: false}, error: {error: undefined as Error | undefined}},
        responseError: undefined as {AlreadyRunning: null} | undefined,
        setResponseError: vi.fn(),
        updateFeature: vi.fn()
    }
}));

vi.mock('frontend/src/api/contract/useICCallContract', () => ({
    useICCanisterCallContract: (method: string) => (method === 'startRun' ? actors.start : {call: method === 'connectNeuron' ? actors.connect : undefined})
}));
vi.mock('frontend/src/context/canister/CanisterProvider', () => ({
    useCanisterContext: () => ({logger: undefined})
}));

type CommandStorage = Parameters<typeof useStartRunCommand>[0];
let root: Root;

function snapshot(run?: {id: bigint; origin: {Manual: null} | {Timer: null}}): StorageInformation {
    return {state: {run: run ? [run] : [], last_run: []}} as StorageInformation;
}

function storageFixture() {
    const initial = snapshot();
    const storage = {
        state: {type: 'available', data: {type: 'Owner', state: initial}},
        ownerSnapshot: initial,
        commandInProgress: false,
        setCommandInProgress: vi.fn(),
        applyStorageInformation: vi.fn(),
        refreshAfterCommand: vi.fn(async () => {})
    } satisfies CommandStorage;
    return storage;
}

async function mountCommand<T>(useCommand: () => T) {
    let current!: T;
    function Probe() {
        const command = useCommand();
        useLayoutEffect(() => {
            current = command;
        }, [command]);
        return null;
    }
    await act(async () => root.render(createElement(Probe)));
    return () => current;
}

beforeEach(() => {
    vi.resetAllMocks();
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    root = createRoot(document.createElement('div'));
    actors.start.feature.error.error = undefined;
    actors.start.responseError = undefined;
    actors.start.updateFeature.mockImplementation(({error}: {error: {error: Error | undefined}}) => {
        actors.start.feature.error = error;
    });
});

afterEach(() => {
    act(() => root.unmount());
    vi.unstubAllGlobals();
});

describe('useNeuronSelectionCommand', () => {
    it('reads a fresh selection after a version conflict without sending the command again', async () => {
        const storage = storageFixture();
        actors.connect.mockResolvedValueOnce({Err: {StaleSelectionVersion: null}});
        const command = await mountCommand(() => useNeuronSelectionCommand(storage));

        await expect(command().submit('Connect', 7n, 3n)).resolves.toEqual({type: 'failed'});

        expect(actors.connect).toHaveBeenCalledExactlyOnceWith([{neuron_id: 7n, selection_version: 3n}], expect.any(Object));
        expect(storage.refreshAfterCommand).toHaveBeenCalledTimes(1);
        expect(storage.applyStorageInformation).not.toHaveBeenCalled();
    });

    it('blocks another selection command while the lost reply is being reconciled', async () => {
        const storage = storageFixture();
        const refresh = Promise.withResolvers<void>();
        storage.refreshAfterCommand.mockReturnValueOnce(refresh.promise);
        actors.connect.mockResolvedValueOnce({Thrown: new Error('Connection lost')});
        const command = await mountCommand(() => useNeuronSelectionCommand(storage));

        const original = command().submit('Connect', 7n, 3n);
        await Promise.resolve();
        expect(storage.refreshAfterCommand).toHaveBeenCalledTimes(1);
        await expect(command().submit('Connect', 7n, 3n)).resolves.toEqual({type: 'failed'});
        expect(actors.connect).toHaveBeenCalledTimes(1);
        expect(storage.setCommandInProgress).toHaveBeenCalledExactlyOnceWith(true);

        refresh.resolve();
        await expect(original).resolves.toEqual({type: 'failed'});
        expect(storage.setCommandInProgress).toHaveBeenLastCalledWith(false);
    });
});

describe('useStartRunCommand', () => {
    it('clears a lost-reply error when the new snapshot confirms a manual run', async () => {
        const storage = storageFixture();
        const error = new Error('Connection lost');
        actors.start.feature.error.error = error;
        storage.refreshAfterCommand.mockImplementationOnce(async () => {
            storage.ownerSnapshot = snapshot({id: 8n, origin: {Manual: null}});
        });
        actors.start.call.mockImplementationOnce(async (_args: unknown, options: {onThrownErrorBeforeExit: () => Promise<void>}) => {
            await options.onThrownErrorBeforeExit();
            return {Thrown: error};
        });
        const command = await mountCommand(() => useStartRunCommand(storage));

        await act(async () => command().startRun());

        expect(storage.refreshAfterCommand).toHaveBeenCalledTimes(1);
        expect(actors.start.call).toHaveBeenCalledTimes(1);
        expect(command().error).toBeUndefined();
    });

    it('keeps the conflict visible when the refreshed snapshot only shows a timer run', async () => {
        const storage = storageFixture();
        actors.start.responseError = {AlreadyRunning: null};
        storage.refreshAfterCommand.mockImplementationOnce(async () => {
            storage.ownerSnapshot = snapshot({id: 8n, origin: {Timer: null}});
        });
        actors.start.call.mockImplementationOnce(async (_args: unknown, options: {onResponseErrorBeforeExit: () => Promise<void>}) => {
            await options.onResponseErrorBeforeExit();
            return {Err: {AlreadyRunning: null}};
        });
        const command = await mountCommand(() => useStartRunCommand(storage));

        await act(async () => command().startRun());

        expect(storage.refreshAfterCommand).toHaveBeenCalledTimes(1);
        expect(actors.start.call).toHaveBeenCalledTimes(1);
        expect(command().error).toBe('A run is already in progress.');
    });
});
