import {useLayoutEffect, useState} from 'react';
import type {Logger} from '../../utils/logger/Logger';
import {createLogSessionGuard} from './logger';

export const useSessionLogger = (base: Logger): Logger => {
    const [scope] = useState(() => {
        let mounted = true;
        return {
            logger: base.withGuard(createLogSessionGuard(() => mounted)),
            activate: () => {
                mounted = true;
                return () => {
                    mounted = false;
                };
            }
        };
    });
    useLayoutEffect(() => scope.activate(), [scope]);
    return scope.logger;
};
