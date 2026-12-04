export const IS_LOCAL = import.meta.env.VITE_IC_NETWORK === 'local';

export function getInternetIdentityProvider() {
    if (!IS_LOCAL) {
        return undefined;
    }
    const authorizeUrl = import.meta.env.VITE_INTERNET_IDENTITY_URL;
    const canisterId = import.meta.env.VITE_INTERNET_IDENTITY_CANISTER_ID;
    if (!authorizeUrl || !canisterId) {
        throw new Error('Set both VITE_INTERNET_IDENTITY_URL and VITE_INTERNET_IDENTITY_CANISTER_ID');
    }
    return {authorizeUrl, canisterId};
}
