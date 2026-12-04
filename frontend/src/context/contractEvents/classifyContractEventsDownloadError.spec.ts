import {HttpErrorCode, RejectError, ReplicaRejectCode, requestIdOf, TransportError, UncertifiedRejectErrorCode} from '@icp-sdk/core/agent';
import {describe, expect, it} from 'vitest';
import {classifyContractEventsDownloadError} from './classifyContractEventsDownloadError';

const oversizedReply = 'Error from Canister aaaaa-aa: Canister violated contract: ic0.msg_reply_data_append: application payload size (5994846) cannot be larger than 3145728.';
const reject = (message: string) => RejectError.fromCode(new UncertifiedRejectErrorCode(requestIdOf({}), ReplicaRejectCode.CanisterError, message, 'IC0504', undefined));

describe('classifyContractEventsDownloadError', () => {
    it('identifies the replica reply-size rejection so the page can shrink', () => {
        expect(classifyContractEventsDownloadError(reject(oversizedReply))).toBe('replySize');
    });

    it('keeps the same page size for an unrelated rejection with the same replica code', () => {
        expect(classifyContractEventsDownloadError(reject('Unrelated canister error'))).toBe('retry');
    });

    it.each([401, 403])('identifies HTTP %i as lost access', (status) => {
        const error = TransportError.fromCode(new HttpErrorCode(status, 'Access denied', []));
        expect(classifyContractEventsDownloadError(error)).toBe('access');
    });

    it('treats invalid Candid framing as a damaged response', () => {
        expect(classifyContractEventsDownloadError(new Error('Wrong magic number: expected DIDL'))).toBe('response');
    });

    it('allows retry after a temporary network failure', () => {
        expect(classifyContractEventsDownloadError(new TypeError('Network request failed'))).toBe('retry');
    });
});
