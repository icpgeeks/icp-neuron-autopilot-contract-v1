import {ConfigProvider, Flex, Modal} from 'antd';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {assertNever} from 'frontend/src/utils/core/typescript/typescriptAddons';
import {useCallback, useEffect, useState} from 'react';
import {ReportUnavailableError} from '../../../context/runReports/reportResponse';
import {useRunReport} from '../../../context/runReports/useRunReport';
import {latestRunOutcome} from '../../../context/storage/latestRunPresentation';
import {runOriginLabel} from '../../../context/storage/runLabels';
import {DefaultButton} from '../../widgets/button/DefaultButton';
import {KeyValueRow} from '../../widgets/KeyValueRow';
import {ModalTitle} from '../../widgets/ModalTitle';
import {DEFAULT_MODAL_PROPS, MODAL_CONTENT_GAP} from '../../widgets/modalUtils';
import {PanelLoadingComponent} from '../../widgets/PanelLoadingComponent';
import {DataEmptyStub} from '../../widgets/stub/DataEmptyStub';
import {TimestampComponent} from '../../widgets/TimestampComponent';
import {ReportLoadError} from './ReportLoadError';
import {ReportTabs} from './ReportTabs';

export const RunReportModal = ({runId, onClose}: {runId: bigint; onClose: () => void}) => (
    <Modal
        {...DEFAULT_MODAL_PROPS}
        closable
        className="gf-run-report-modal"
        title={<ModalTitle>{i18.report.runReport}</ModalTitle>}
        styles={{...DEFAULT_MODAL_PROPS.styles, header: {marginBottom: MODAL_CONTENT_GAP}}}
        open
        onCancel={onClose}
        footer={
            <DefaultButton block onClick={onClose}>
                {i18.common.button.closeButton}
            </DefaultButton>
        }>
        <ConfigProvider theme={{components: {List: {itemPaddingSM: 'var(--ant-padding-xxs) 0'}, Pagination: {itemBg: 'transparent', itemActiveBg: 'transparent'}}}}>
            <Content key={formatInteger(runId)} runId={runId} />
        </ConfigProvider>
    </Modal>
);

const Content = ({runId}: {runId: bigint}) => {
    const {state, refresh, fetching, invalidate} = useRunReport(runId);
    const [evicted, setEvicted] = useState(false);
    const onEvicted = useCallback(() => setEvicted(true), []);
    useEffect(() => {
        void refresh();
        return invalidate;
    }, [refresh, invalidate]);
    if (evicted || (state.type === 'notAvailable' && state.error instanceof ReportUnavailableError)) {
        return (
            <div role="status">
                <DataEmptyStub description={i18.report.runNotFound} />
            </div>
        );
    }
    switch (state.type) {
        case 'loading':
            return <PanelLoadingComponent message={i18.report.loadingReport} />;
        case 'notAvailable':
            return <ReportLoadError retry={refresh} loading={fetching} />;
        case 'available': {
            const {run} = state.data;
            const outcome = latestRunOutcome(run.outcome);
            return (
                <Flex vertical gap={MODAL_CONTENT_GAP}>
                    <Flex vertical gap={8}>
                        <KeyValueRow label={i18.home.latestRun.type} value={runOriginLabel(run.origin)} justify="space-between" gap={8} wrap />
                        <KeyValueRow label={i18.history.date} value={<TimestampComponent value={run.started_at} />} justify="space-between" gap={8} wrap />
                        <KeyValueRow label={i18.home.latestRun.status} value={<span className={outcome.className}>{outcome.label}</span>} justify="space-between" gap={8} wrap />
                    </Flex>
                    <ReportTabs report={state.data} onEvicted={onEvicted} />
                </Flex>
            );
        }
        default:
            return assertNever(state);
    }
};
