import {DashboardOutlined, ExportOutlined, MenuOutlined, SafetyCertificateOutlined} from '@ant-design/icons';
import {Dropdown, Flex, Switch, type MenuProps} from 'antd';
import {i18} from 'frontend/src/i18';
import {isTimeReached} from 'frontend/src/utils/core/date/duration';
import {useState} from 'react';
import {Link} from 'react-router-dom';
import {EXTERNAL_LINKS, NEURON_LIST_PATHS, RUNS_PATH} from '../../../../constants';
import {useAuthContext} from '../../../../context/auth/AuthProvider';
import {useConnectModal} from '../../../../context/auth/ConnectModalProvider';
import {useCurrentCanisterIdContext} from '../../../../context/canisterId/CurrentCanisterIdProvider';
import {useMediaTheme} from '../../../../context/mediaTheme/MediaThemeProvider';
import {usePublicStatusContext} from '../../../../context/status/PublicStatusProvider';
import {useStorageContext} from '../../../../context/storage/StorageProvider';
import {useDynamicTickForTargetTime} from '../../../../hook/useDynamicTickForTargetTime';
import {useWindowSize} from '../../../../hook/useWindowSize';
import {formatRemainingDuration} from '../../../../utils/core/date/format';
import {IconOnlyButton} from '../../../widgets/button/IconOnlyButton';
import {ExternalLink} from '../../../widgets/ExternalLink';
import {RemoteValue} from '../../../widgets/RemoteValue';
import {DisconnectModal} from '../../auth/DisconnectModal';
import {Cycles} from '../../common/Cycles';

export const Toolbar = () => (
    <>
        <div className="gf-toolbarHeader">
            <Link to="/">
                <span className="gf-noWrap">{i18.toolbar.icpNeuron}</span>&nbsp;<span className="gf-noWrap">{i18.toolbar.autopilot}</span>
            </Link>
        </div>
        <Flex wrap={false} gap={16} justify="space-between" align="center" className="gf-toolbarCardBody">
            <ToolbarLeft />
            <ToolbarMenu />
        </Flex>
    </>
);

const ToolbarLeft = () => {
    const {width} = useWindowSize(50);
    const vertical = width < 401;
    const {certificate} = usePublicStatusContext();
    const {feature: canisterIdFeature} = useCurrentCanisterIdContext();
    const expiry = certificate.data?.contract_certificate.expiration;
    useDynamicTickForTargetTime(expiry);
    const expired = isTimeReached(expiry);
    const certificateLabel = expired ? i18.toolbar.expired : (formatRemainingDuration(expiry, {firstTokenOnly: true, showMillis: true}) ?? i18.common.unavailable);
    const canisterIdError = canisterIdFeature.error.isError ? <span className="gf-ant-color-error">{i18.common.error.valueFailedToLoadShort}</span> : null;
    return (
        <Flex gap={vertical ? 4 : 32} className="gf-toolbarCardBodyLeft" align={vertical ? undefined : 'center'} vertical={vertical}>
            <Link to="/status">
                <Flex gap={8} align="center" className={expired ? 'gf-ant-color-error' : undefined}>
                    <SafetyCertificateOutlined />
                    {canisterIdError ?? <RemoteValue request={certificate}>{() => <span className="gf-noWrap">{certificateLabel}</span>}</RemoteValue>}
                </Flex>
            </Link>
            <Link to="/status">
                <Flex gap={8} align="center">
                    <DashboardOutlined />
                    {canisterIdError ?? <Cycles compact />}
                </Flex>
            </Link>
        </Flex>
    );
};

const ToolbarMenu = () => {
    const {identity, busy} = useAuthContext();
    const {openConnectModal} = useConnectModal();
    const {state} = useStorageContext();
    const owner = identity !== undefined && state.type === 'available' && state.data.type === 'Owner';
    const {resolvedTheme, toggleTheme} = useMediaTheme();
    const [open, setOpen] = useState(false);
    const [disconnectOpen, setDisconnectOpen] = useState(false);
    const items: MenuProps['items'] = [
        {key: 'home', label: <Link to="/">{i18.toolbar.home}</Link>},
        ...(owner ? [{key: 'neurons', label: <Link to={NEURON_LIST_PATHS.Connected}>{i18.common.neurons}</Link>}] : []),
        ...(owner ? [{key: 'history', label: <Link to={RUNS_PATH}>{i18.history.runs}</Link>}] : []),
        ...(owner ? [{key: 'settings', label: <Link to="/settings">{i18.settings.settings}</Link>}] : []),
        {key: 'status', label: <Link to="/status">{i18.toolbar.status}</Link>},
        {key: 'about', label: <Link to="/about">{i18.toolbar.about}</Link>},
        {type: 'divider'},
        {
            key: 'darkMode',
            label: (
                <Flex gap={8} align="center" justify="space-between">
                    <span>{i18.toolbar.darkMode}</span>
                    <Switch
                        checked={resolvedTheme === 'dark'}
                        size="small"
                        onClick={(_, event) => {
                            event.stopPropagation();
                            event.preventDefault();
                            toggleTheme();
                        }}
                    />
                </Flex>
            )
        },
        {type: 'divider'},
        {
            key: 'terms',
            label: (
                <ExternalLink href={EXTERNAL_LINKS.termsOfUse}>
                    {i18.toolbar.termsOfUse} <ExportOutlined className="gf-font-size-smaller" />
                </ExternalLink>
            )
        },
        {
            key: 'sourceCode',
            label: (
                <ExternalLink href={EXTERNAL_LINKS.sourceCode}>
                    {i18.toolbar.sourceCode} <ExportOutlined className="gf-font-size-smaller" />
                </ExternalLink>
            )
        },
        {
            key: 'faq',
            label: (
                <ExternalLink href={EXTERNAL_LINKS.faq}>
                    {i18.toolbar.faq} <ExportOutlined className="gf-font-size-smaller" />
                </ExternalLink>
            )
        },
        {type: 'divider'},
        {key: identity ? 'disconnect' : 'connect', label: identity ? i18.auth.disconnect : i18.auth.connect, disabled: busy}
    ];
    const onClick: MenuProps['onClick'] = ({key}) => {
        if (key === 'darkMode') {
            toggleTheme();
            return;
        }
        setOpen(false);
        if (key === 'connect') {
            openConnectModal();
        }
        if (key === 'disconnect') {
            setDisconnectOpen(true);
        }
    };
    return (
        <>
            <Dropdown
                menu={{items, style: {minWidth: '200px'}, onClick}}
                placement="bottomRight"
                trigger={['click']}
                open={open}
                onOpenChange={(next, info) => {
                    if (info.source === 'trigger' || next) {
                        setOpen(next);
                    }
                }}>
                <IconOnlyButton type="default" icon={<MenuOutlined />} aria-label={i18.toolbar.menu} />
            </Dropdown>
            {disconnectOpen ? <DisconnectModal onClose={() => setDisconnectOpen(false)} /> : null}
        </>
    );
};
