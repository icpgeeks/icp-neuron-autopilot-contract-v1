import {QuestionCircleOutlined} from '@ant-design/icons';
import {Flex} from 'antd';
import type {TooltipPlacement} from 'antd/es/tooltip/index';
import {JSON_COPY_OPTIONS, jsonStringify} from 'frontend/src/utils/core/json/json';
import {useMemo, type ReactNode} from 'react';
import {AbstractPopover} from './AbstractPopover';
import {DebugJsonCollapseContent} from './DebugJsonCollapseContent';
import {CopyButton} from './form/CopyButton';

type Props = {
    data: any;
    title?: ReactNode;
    placement?: TooltipPlacement;
    canCopy?: () => boolean;
};

export const DebugPopupWithData = (props: Props) => {
    const {data, title, placement, canCopy} = props;

    const content = (
        <div
            style={{
                fontSize: 10,
                overflow: 'auto',
                maxHeight: 400,
                maxWidth: 400
            }}>
            <DebugJsonCollapseContent data={data} />
        </div>
    );

    const copyButton: ReactNode = useMemo(() => {
        return <CopyButton text={() => (canCopy?.() === false ? undefined : jsonStringify(data, undefined, JSON_COPY_OPTIONS))} size="small" type="text" />;
    }, [canCopy, data]);

    return (
        <AbstractPopover
            title={
                <Flex gap={8} justify="space-between">
                    {title}
                    {copyButton}
                </Flex>
            }
            content={content}
            placement={placement}
            body={<QuestionCircleOutlined style={{fontSize: 10}} />}
        />
    );
};
