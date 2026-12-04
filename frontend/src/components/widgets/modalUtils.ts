import type {ModalProps} from 'antd';
import {MODAL_WIDTH} from '../../constants';

export const MODAL_CONTENT_GAP = 16;
export const MODAL_BUTTON_GAP = 8;

export const DEFAULT_MODAL_PROPS: ModalProps = {
    destroyOnHidden: true,
    width: MODAL_WIDTH,
    closable: false,
    maskClosable: false,
    keyboard: false,
    footer: null,
    styles: {footer: {marginTop: MODAL_CONTENT_GAP}}
};
