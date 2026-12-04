import {CheckOutlined, CopyOutlined} from '@ant-design/icons';
import {Button} from 'antd';
import type {ButtonType} from 'antd/es/button';
import type {SizeType} from 'antd/es/config-provider/SizeContext';
import copy from 'copy-to-clipboard';
import {delayPromise} from 'frontend/src/utils/core/promise/promiseUtils';
import {useCallback, useState} from 'react';

export const CopyButton = ({
    text,
    disabled,
    className,
    size = 'large',
    type = 'default'
}: {
    text: string | (() => string | undefined);
    disabled?: boolean;
    className?: string;
    size?: SizeType;
    type?: ButtonType;
}) => {
    const [icon, setIcon] = useState(<CopyOutlined />);

    const onClick = useCallback(async () => {
        const value = typeof text === 'function' ? text() : text;
        if (value === undefined) {
            return;
        }
        copy(value);
        setIcon(<CheckOutlined />);
        await delayPromise(2000);
        setIcon(<CopyOutlined />);
    }, [text]);

    return <Button onClick={onClick} icon={icon} size={size} disabled={disabled} className={className} type={type} />;
};
