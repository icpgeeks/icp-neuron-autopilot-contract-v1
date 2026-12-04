// @vitest-environment jsdom
import {act, useLayoutEffect} from 'react';
import {createRoot, type Root} from 'react-dom/client';
import {MemoryRouter, useLocation} from 'react-router-dom';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import {Logger} from '../utils/logger/Logger';
import {type ListState, type RemoteDataProvider, useRemoteListWithUrlState} from './useRemoteListWithUrlState';

const defaultState: ListState = {
    currentPage: 1,
    pageSize: 10,
    sort: [{field: 'created', order: 'descend'}],
    filters: {status: ['active']}
};

let root: Root;

beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    root = createRoot(document.createElement('div'));
});

afterEach(() => {
    act(() => root.unmount());
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
});

async function mountList(query: Record<string, string>) {
    const load = vi.fn<RemoteDataProvider<number>>().mockResolvedValue({data: [1], total: 100});
    const logger = new Logger();
    const listOptions = {initialState: defaultState, queryParametersPrefix: 'list.'};
    let current!: {list: ReturnType<typeof useRemoteListWithUrlState<number>>; search: string};

    function Probe() {
        const list = useRemoteListWithUrlState(load, listOptions, logger);
        const {search} = useLocation();
        useLayoutEffect(() => {
            current = {list, search};
        }, [list, search]);
        return null;
    }

    const search = new URLSearchParams(query);
    await act(async () => {
        root.render(
            <MemoryRouter initialEntries={['/?' + search.toString()]}>
                <Probe />
            </MemoryRouter>
        );
    });
    return {load, current: () => current};
}

describe('useRemoteListWithUrlState', () => {
    it('passes sort order and decoded filter values from the URL to the loader', async () => {
        const {load, current} = await mountList({
            'list.currentPage': '2',
            'list.pageSize': '5',
            'list.sort': '-created,name',
            'list.filters': 'state:active,paused;label:North%2C%20East,50%25'
        });
        expect(load).toHaveBeenCalledExactlyOnceWith({
            currentPage: 2,
            pageSize: 5,
            sort: [
                {field: 'created', order: 'descend'},
                {field: 'name', order: 'ascend'}
            ],
            filters: {state: ['active', 'paused'], label: ['North, East', '50%']}
        });
        expect(current().list.remoteData).toEqual([1]);
    });

    it('passes the configured defaults when the URL has no list parameters', async () => {
        const {load} = await mountList({'other.sort': 'name', 'other.filters': 'status:closed'});
        expect(load).toHaveBeenCalledExactlyOnceWith(defaultState);
    });

    it('writes and reads updates while keeping unrelated query parameters', async () => {
        const {load, current} = await mountList({source: 'menu'});
        const sort: ListState['sort'] = [{field: 'name', order: 'ascend'}];
        const filters = {label: ['North, East']};

        await act(async () => current().list.updateListState({sort, filters}));

        const params = new URLSearchParams(current().search);
        expect(params.get('list.sort')).toBe('name');
        expect(params.get('list.filters')).toBe('label:North%2C%20East');
        expect(params.get('source')).toBe('menu');
        expect(load).toHaveBeenLastCalledWith({...defaultState, sort, filters});
    });
});

describe('useRemoteListWithUrlState when a list value cannot be decoded', () => {
    beforeEach(() => {
        const decode = globalThis.decodeURIComponent;
        vi.spyOn(globalThis, 'decodeURIComponent').mockImplementation((value) => {
            if (value === 'unreadable') {
                throw new URIError('Simulated decoding failure');
            }
            return decode(value);
        });
    });

    it('loads the list with the remaining sort fields and filter values', async () => {
        const {load, current} = await mountList({
            'list.sort': '-created,unreadable,name',
            'list.filters': 'state:active,unreadable;unreadable:ignored;label:North'
        });

        expect(load).toHaveBeenCalledExactlyOnceWith({
            ...defaultState,
            sort: [
                {field: 'created', order: 'descend'},
                {field: 'name', order: 'ascend'}
            ],
            filters: {state: ['active'], label: ['North']}
        });
        expect(current().list.remoteData).toEqual([1]);
    });

    it('loads the list with the defaults when none of the URL values can be read', async () => {
        const {load} = await mountList({'list.sort': '-unreadable', 'list.filters': 'state:unreadable'});

        expect(load).toHaveBeenCalledExactlyOnceWith(defaultState);
    });
});
