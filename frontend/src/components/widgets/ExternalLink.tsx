import type {PropsWithChildren} from 'react';

type Props = {
    href: string;
    title?: string;
    className?: string;
    'aria-label'?: string;
};

export const ExternalLink = ({children, ...props}: PropsWithChildren<Props>) => (
    <a {...props} target="_blank" rel="noreferrer">
        {children}
    </a>
);
