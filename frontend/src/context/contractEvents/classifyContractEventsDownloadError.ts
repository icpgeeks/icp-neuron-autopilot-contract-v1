import {
    AgentError,
    CborDecodeErrorCode,
    DerDecodeErrorCode,
    ErrorKindEnum,
    ExcessiveSignaturesErrorCode,
    HashTreeDecodeErrorCode,
    HttpErrorCode,
    IdentityInvalidErrorCode,
    MalformedPublicKeyErrorCode,
    MalformedSignatureErrorCode,
    MissingSignatureErrorCode,
    ReplicaRejectCode,
    UncertifiedRejectErrorCode
} from '@icp-sdk/core/agent';
import {IDL} from '@icp-sdk/core/candid';

// Match the replica reply-size failure without matching application messages or other IC0504 errors.
const replySizeRejection = /^Error from Canister [a-z0-9-]+: Canister violated contract: ic0\.msg_reply_data_append: application payload size \(\d+\) cannot be larger than \d+\b/;

// The SDK reports some Candid framing failures as ordinary Error objects.
const candidFramingFailure = /^(?:Message length smaller than magic number$|Wrong magic number:|Wrong number of return values$|decode: Left-over bytes$)/;

export function classifyContractEventsDownloadError(error: Error): 'replySize' | 'access' | 'response' | 'retry' {
    if (error instanceof AgentError) {
        const {kind, code} = error;
        if (
            kind === ErrorKindEnum.Reject &&
            code instanceof UncertifiedRejectErrorCode &&
            code.rejectCode === ReplicaRejectCode.CanisterError &&
            code.rejectErrorCode === 'IC0504' &&
            replySizeRejection.test(code.rejectMessage)
        ) {
            return 'replySize';
        }
        if (code instanceof IdentityInvalidErrorCode || (code instanceof HttpErrorCode && (code.status === 401 || code.status === 403))) {
            return 'access';
        }
        if (
            kind === ErrorKindEnum.Trust ||
            code instanceof CborDecodeErrorCode ||
            code instanceof HashTreeDecodeErrorCode ||
            code instanceof DerDecodeErrorCode ||
            code instanceof ExcessiveSignaturesErrorCode ||
            code instanceof MalformedPublicKeyErrorCode ||
            code instanceof MalformedSignatureErrorCode ||
            code instanceof MissingSignatureErrorCode
        ) {
            return 'response';
        }
    }
    if (error instanceof IDL.CandidDecodeError || candidFramingFailure.test(error.message)) {
        return 'response';
    }
    return 'retry';
}
