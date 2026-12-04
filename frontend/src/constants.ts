export const SESSION_TIME_TO_LIVE_NANOS = 1_209_600_000_000_000n;
export const DEFAULT_PAGE_SIZE = 5;
export const FOUND_NEURONS_PAGE_SIZE = 20;
// Keep in sync with SELECTION_PAGE_SIZE in backend/impl/src/model/selection.rs.
export const SAVED_NEURONS_PAGE_SIZE = 20;
// Keep in sync with bulk_neuron_selection_limit in backend/impl/src/components/factory.rs.
export const BULK_NEURON_SELECTION_LIMIT = 10_000;
export const EVENTS_PAGE_SIZE = 5;
// Keep in sync with max_events_per_page in backend/impl/src/components/factory.rs.
export const CONTRACT_EVENTS_DOWNLOAD_PAGE_SIZE = 100n;
export const CONTRACT_EVENTS_DOWNLOAD_MAX_PENDING_PAGES = 4;
export const CONTRACT_EVENTS_DOWNLOAD_PAGES_BEFORE_GROWTH = 3;
export const CONTRACT_EVENTS_DOWNLOAD_MAX_BYTES = 200 * 1024 * 1024;
export const CONTRACT_EVENTS_DISK_RECOVERY_MAX_MEMORY_BYTES = 100 * 1024 * 1024;
export const CONTRACT_EVENTS_DOWNLOAD_SAVE_GRACE_MS = 15 * 60 * 1000;
export const CONTRACT_EVENTS_DOWNLOAD_STALE_FILE_MS = 10 * 60 * 1000;
export const HISTORY_PAGE_SIZE = 20;
export const RUNS_PATH = '/runs';
export const NEURON_LIST_PATHS = {
    Connected: '/connectedNeurons',
    Blocked: '/blockedNeurons',
    Found: '/foundNeurons'
} as const;
export const REPORT_PAGE_SIZE = 5;
export const LATEST_RUN_COUNT = 5n;
export const REPORT_PROPOSALS_PAGE_SIZE = 5;
export const REPORT_BALLOTS_PAGE_SIZE = 15;
export const REPORT_FOLLOWING_PAGE_SIZE = 15;
export const MODAL_WIDTH = 615;

const REPOSITORY_URL = 'https://github.com/icpgeeks/icp-neuron-autopilot-contract-v1';
const DOCUMENTATION_URL = `${REPOSITORY_URL}/blob/main`;
const FAQ_URL = `${DOCUMENTATION_URL}/FAQ.md`;

export type FAQFragment = 'validation' | 'risks' | 'top-up' | 'contract-certificate' | 'upgrade';
export const getFAQUrl = (fragment: FAQFragment) => `${FAQ_URL}#${fragment}`;

export const EXTERNAL_LINKS = {
    validation: getFAQUrl('validation'),
    faq: FAQ_URL,
    termsOfUse: `${DOCUMENTATION_URL}/TERMS.md`,
    risks: getFAQUrl('risks'),
    sourceCode: REPOSITORY_URL
};
