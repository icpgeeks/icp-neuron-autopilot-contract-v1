import {Flex, Form, Select} from 'antd';
import {useFallbackVoteForm, type Vote} from 'frontend/src/context/storage/useFallbackVoteForm';
import {i18} from 'frontend/src/i18';
import type {ActivatedStorage} from 'src/declarations/contract/contract.did';
import {PanelCard} from '../../widgets/PanelCard';
import {PanelHeader} from '../../widgets/PanelHeader';
import {ErrorAlert} from '../../widgets/alert/ErrorAlert';
import {RequestError} from '../../widgets/alert/RequestError';
import {DefaultButton} from '../../widgets/button/DefaultButton';
import {PrimaryButton} from '../../widgets/button/PrimaryButton';

type Props = {
    storage: ActivatedStorage;
    refresh: () => Promise<void>;
    fetching: boolean;
    error?: Error;
};
const options: Array<{label: string; value: Vote}> = [
    {label: i18.common.no, value: 'No'},
    {label: i18.common.yes, value: 'Yes'}
];

export const FallbackVotePanel = ({storage, refresh, fetching, error}: Props) => {
    const form = useFallbackVoteForm(storage, error);
    return (
        <PanelCard>
            <Flex vertical gap={16}>
                <PanelHeader title={i18.settings.fallbackVoteTitle} description={i18.settings.fallbackVoteDescription} />
                {error ? <RequestError message={i18.common.error.unableTo} retry={refresh} loading={fetching} /> : null}
                <Form layout="vertical" onFinish={() => void form.save()}>
                    <Form.Item label={i18.settings.vote} htmlFor="fallback-vote">
                        <Select<Vote> id="fallback-vote" style={{width: '100%'}} value={form.value} options={options} disabled={form.disabled} onChange={form.onChange} />
                    </Form.Item>
                    <Flex vertical gap={16}>
                        {form.activeRun ? <div className="gf-ant-color-secondary">{i18.settings.fallbackLockedExplanation}</div> : null}
                        {!error && form.error ? <ErrorAlert message={form.error} /> : null}
                        <Flex gap={8}>
                            <PrimaryButton className="gf-flex-auto" htmlType="submit" loading={form.saving} disabled={form.disabled || form.unchanged}>
                                {i18.settings.saveChanges}
                            </PrimaryButton>
                            <DefaultButton className="gf-flex-auto" disabled={fetching || form.busy || form.unchanged} onClick={form.cancel}>
                                {i18.common.button.cancelButton}
                            </DefaultButton>
                        </Flex>
                    </Flex>
                </Form>
            </Flex>
        </PanelCard>
    );
};
