import {useEffect} from 'react';

const RAW_HOST_SUFFIX = '.raw.icp0.io';
const CERTIFIED_HOST_SUFFIX = '.icp0.io';

export const useRedirectFromRaw = () => {
    useEffect(() => {
        const url = new URL(window.location.href);
        if (url.hostname.endsWith(RAW_HOST_SUFFIX)) {
            url.hostname = url.hostname.slice(0, -RAW_HOST_SUFFIX.length) + CERTIFIED_HOST_SUFFIX;
            window.location.assign(url.href);
        }
    }, []);
};
