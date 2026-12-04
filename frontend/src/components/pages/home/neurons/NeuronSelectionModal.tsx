import {Flex, Modal, Typography} from 'antd';
import {BULK_NEURON_SELECTION_LIMIT} from 'frontend/src/constants';
import type {SelectionResult} from 'frontend/src/context/neurons/useNeuronSelectionCommand';
import {i18} from 'frontend/src/i18';
import {formatInteger} from 'frontend/src/utils/core/number/format';
import {useId, useRef, useState} from 'react';
import {ModalTitle} from '../../../widgets/ModalTitle';
import {ErrorAlert} from '../../../widgets/alert/ErrorAlert';
import {WarningAlert} from '../../../widgets/alert/WarningAlert';
import {DefaultButton} from '../../../widgets/button/DefaultButton';
import {PrimaryButton} from '../../../widgets/button/PrimaryButton';
import {DEFAULT_MODAL_PROPS, MODAL_BUTTON_GAP, MODAL_CONTENT_GAP} from '../../../widgets/modalUtils';

type Props = {
    actionLabel: string;
    target: {neuronId: bigint} | {count: number};
    confirmation: (target: string) => string;
    warning?: string;
    busy: boolean;
    disabled: boolean;
    stale: boolean;
    onConfirm: () => Promise<SelectionResult>;
    onClose: () => void;
};

export const NeuronSelectionModal = ({actionLabel, target, confirmation, warning, busy, disabled, stale, onConfirm, onClose}: Props) => {
    const titleId = useId();
    const pending = useRef(false);
    const [failure, setFailure] = useState<Exclude<SelectionResult, {type: 'applied'}>>();
    const [sending, setSending] = useState(false);
    const submitting = busy || sending;
    const localLimit = 'count' in target && target.count > BULK_NEURON_SELECTION_LIMIT ? {count: target.count, limit: BULK_NEURON_SELECTION_LIMIT} : undefined;
    const limit = failure?.type === 'tooManyNeurons' ? failure : localLimit;
    const confirmDisabled = disabled || stale || submitting || limit !== undefined;
    const errorMessage = stale
        ? i18.neurons.selectionChanged
        : limit
          ? i18.neurons.tooManyNeurons(formatInteger(limit.count), formatInteger(limit.limit))
          : failure
            ? i18.common.error.unableTo
            : undefined;
    const close = () => {
        if (!submitting && !pending.current) {
            onClose();
        }
    };
    const confirm = async () => {
        if (confirmDisabled || pending.current) {
            return;
        }
        pending.current = true;
        setSending(true);
        try {
            const result = await onConfirm();
            if (result.type === 'applied') {
                onClose();
            } else {
                setFailure(result);
            }
        } catch {
            setFailure({type: 'failed'});
        } finally {
            pending.current = false;
            setSending(false);
        }
    };
    return (
        <Modal {...DEFAULT_MODAL_PROPS} open onCancel={close} aria-labelledby={titleId}>
            <Flex vertical gap={MODAL_CONTENT_GAP}>
                <ModalTitle id={titleId}>{actionLabel}</ModalTitle>
                <Typography.Text>{confirmation('count' in target ? formatInteger(target.count) : target.neuronId.toString())}</Typography.Text>
                {warning ? <WarningAlert message={warning} /> : null}
                {errorMessage ? <ErrorAlert message={errorMessage} /> : null}
                <Flex gap={MODAL_BUTTON_GAP}>
                    <DefaultButton className="gf-flex-auto" disabled={submitting} onClick={close}>
                        {i18.common.button.cancelButton}
                    </DefaultButton>
                    <PrimaryButton className="gf-flex-auto" disabled={confirmDisabled} loading={submitting} onClick={() => void confirm()}>
                        {actionLabel}
                    </PrimaryButton>
                </Flex>
            </Flex>
        </Modal>
    );
};
