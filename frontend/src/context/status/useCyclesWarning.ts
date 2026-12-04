import {useOwnerCycles} from './useOwnerCycles';

export const useCyclesWarning = (): 'warning' | 'critical' | undefined => {
    const cycles = useOwnerCycles();
    if (cycles === undefined) {
        return undefined;
    }
    if (cycles.current_cycles <= cycles.critical_threshold_cycles) {
        return 'critical';
    }
    if (cycles.current_cycles <= cycles.warning_threshold_cycles) {
        return 'warning';
    }
    return undefined;
};
