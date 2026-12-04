import {toError} from '../error/toError';
import {jsonStringify} from '../json/json';

type AdvancedOptions<A extends Array<any>> = {
    serializeArguments?: (args: A) => string;
};

export function reusePromiseWrapper<A extends Array<any>, R>(fn: (...args: A) => Promise<R>, options: AdvancedOptions<A> = {}): (...args: A) => Promise<R> {
    const cache = new Map<string, Promise<R>>();
    const serializer = options.serializeArguments ?? ((args: A) => jsonStringify(args));

    return (...args: A): Promise<R> => {
        let key: string;
        try {
            key = serializer(args);
        } catch (error) {
            throw new Error(`Arguments are not serializable`, {cause: toError(error)});
        }

        const existing = cache.get(key);
        if (existing != undefined) {
            return existing;
        }

        const task = async () => {
            try {
                return await fn(...args);
            } finally {
                cache.delete(key);
            }
        };

        const promise = task();
        cache.set(key, promise);
        return promise;
    };
}
