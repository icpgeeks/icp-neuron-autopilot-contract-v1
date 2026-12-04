import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import type {ReportReadError} from 'src/declarations/contract/contract.did';
import {getSingleEntryUnion} from '../../utils/core/typescript/typescriptAddons';

type UnavailableReportKind = 'RunEvicted' | 'RunNotFound';

export class ReportUnavailableError extends Error {
    readonly kind: UnavailableReportKind;

    constructor(kind: UnavailableReportKind) {
        super(i18.report.runNotFound);
        this.kind = kind;
    }
}

export function reportReadError(value: ReportReadError): Error {
    const kind = getSingleEntryUnion(value)?.type;
    if (kind === 'RunEvicted' || kind === 'RunNotFound') {
        return new ReportUnavailableError(kind);
    }
    return new Error(reportError(value));
}

export function reportResponse<T>(response: {Ok: T} | {Err: ReportReadError} | {Thrown: Error}): T {
    if ('Thrown' in response) {
        throw response.Thrown;
    }
    if ('Err' in response) {
        throw reportReadError(response.Err);
    }
    return response.Ok;
}

export function reportError(value: ReportReadError): string {
    const error = getSingleEntryUnion(value);
    if (!error) {
        return i18.report.reportIsUnavailable;
    }
    switch (error.type) {
        case 'NotActivated':
            return i18.common.error.notActivated;
        case 'NotOwner':
            return i18.report.onlyTheOwnerCanReadRunReports;
        case 'RunNotFound':
        case 'RunEvicted':
            return i18.report.runNotFound;
        case 'ReportNotFinished':
            return i18.report.theReportIsAvailableAfterTheRunFinishes;
        case 'RecordNotFound':
            return i18.report.thisRecordWasNotFoundInTheReport;
        case 'InvalidPage':
            return i18.report.requestCountRange(formatInteger(error.state.max_count));
        default:
            return assertNever(error);
    }
}
