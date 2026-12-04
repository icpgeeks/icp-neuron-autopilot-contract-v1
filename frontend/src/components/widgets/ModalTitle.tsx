import {Typography} from 'antd';
import type {PropsWithChildren} from 'react';

export const ModalTitle = ({id, children}: PropsWithChildren<{id?: string}>) => (
    <Typography.Title id={id} level={5}>
        {children}
    </Typography.Title>
);
