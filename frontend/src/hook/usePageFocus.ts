import {useEffect, useRef, useState} from 'react';

type UsePageFocusParams = {
    onFocus?: () => void;
    onBlur?: () => void;
    debounceMs?: number;
};

export function usePageFocus({onFocus, onBlur, debounceMs = 100}: UsePageFocusParams) {
    const [isFocused, setIsFocused] = useState(() => document.visibilityState == 'visible' && document.hasFocus());
    const [hasBlurred, setHasBlurred] = useState(false);

    const onFocusRef = useRef(onFocus);
    const onBlurRef = useRef(onBlur);
    const debounceTimeout = useRef<ReturnType<typeof setTimeout> | null>(null);
    const pendingState = useRef<boolean>(isFocused);
    const lostFocus = useRef(!isFocused);

    useEffect(() => {
        onFocusRef.current = onFocus;
        onBlurRef.current = onBlur;
    }, [onFocus, onBlur]);

    useEffect(() => {
        const scheduleStateChange = (nextFocused: boolean) => {
            // Preserve a real loss of focus even when its render is debounced away.
            if (!nextFocused) {
                lostFocus.current = true;
            }
            if (debounceTimeout.current) {
                clearTimeout(debounceTimeout.current);
            }

            pendingState.current = nextFocused;

            debounceTimeout.current = setTimeout(() => {
                if (pendingState.current && lostFocus.current) {
                    lostFocus.current = false;
                    setHasBlurred(true);
                    onFocusRef.current?.();
                } else if (!pendingState.current) {
                    onBlurRef.current?.();
                    setHasBlurred(true);
                }
                setIsFocused(pendingState.current);
            }, debounceMs);
        };

        const handleFocus = () => {
            if (document.visibilityState == 'visible') {
                scheduleStateChange(true);
            }
        };

        const handleBlur = () => {
            scheduleStateChange(false);
        };

        const handleVisibilityChange = () => {
            const visible = document.visibilityState == 'visible' && document.hasFocus();
            scheduleStateChange(visible);
        };

        window.addEventListener('focus', handleFocus);
        window.addEventListener('blur', handleBlur);
        document.addEventListener('visibilitychange', handleVisibilityChange);

        return () => {
            if (debounceTimeout.current) {
                clearTimeout(debounceTimeout.current);
            }
            window.removeEventListener('focus', handleFocus);
            window.removeEventListener('blur', handleBlur);
            document.removeEventListener('visibilitychange', handleVisibilityChange);
        };
    }, [debounceMs]);

    return [isFocused, hasBlurred] as const;
}
