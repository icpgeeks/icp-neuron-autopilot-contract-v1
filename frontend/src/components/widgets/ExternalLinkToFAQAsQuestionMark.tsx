import {QuestionCircleOutlined} from '@ant-design/icons';
import {getFAQUrl, type FAQFragment} from '../../constants';
import {ExternalLink} from './ExternalLink';

export const ExternalLinkToFAQAsQuestionMark = ({label, fragment}: {label: string; fragment: FAQFragment}) => (
    <ExternalLink href={getFAQUrl(fragment)} aria-label={label} title={label}>
        <QuestionCircleOutlined />
    </ExternalLink>
);
