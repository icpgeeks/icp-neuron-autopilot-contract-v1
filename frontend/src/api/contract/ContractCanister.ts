import {Canister, createServices, type CanisterOptions} from '@dfinity/utils';
import type {Principal} from '@icp-sdk/core/principal';
import type {_SERVICE} from 'src/declarations/contract/contract.did';
import {idlFactory} from 'src/declarations/contract/contract.did.js';

type Options = Omit<CanisterOptions<_SERVICE>, 'canisterId'> & {canisterId: Principal};

export class ContractCanister extends Canister<_SERVICE> {
    static create(options: Options) {
        const {service, certifiedService, canisterId} = createServices<_SERVICE>({
            options: {...options, callTransform: undefined, queryTransform: undefined},
            idlFactory,
            certifiedIdlFactory: idlFactory
        });
        return new ContractCanister(canisterId, service, certifiedService);
    }

    getStorageInformation = async () => this.caller({}).get_storage_information({});

    findNeurons = async (parameters: Parameters<_SERVICE['find_neurons']>[0]) => this.caller({}).find_neurons(parameters);

    getNeuronIds = async (parameters: Parameters<_SERVICE['get_neuron_ids']>[0]) => this.caller({}).get_neuron_ids(parameters);

    getNeuronProperties = async (parameters: Parameters<_SERVICE['get_neuron_properties']>[0]) => this.caller({}).get_neuron_properties(parameters);

    connectNeuron = async (parameters: Parameters<_SERVICE['connect_neuron']>[0]) => this.caller({}).connect_neuron(parameters);

    disconnectNeuron = async (parameters: Parameters<_SERVICE['disconnect_neuron']>[0]) => this.caller({}).disconnect_neuron(parameters);

    blockNeuron = async (parameters: Parameters<_SERVICE['block_neuron']>[0]) => this.caller({}).block_neuron(parameters);

    unblockNeuron = async (parameters: Parameters<_SERVICE['unblock_neuron']>[0]) => this.caller({}).unblock_neuron(parameters);

    connectAll = async (parameters: Parameters<_SERVICE['connect_all']>[0]) => this.caller({}).connect_all(parameters);

    disconnectAll = async (parameters: Parameters<_SERVICE['disconnect_all']>[0]) => this.caller({}).disconnect_all(parameters);

    unblockAll = async (parameters: Parameters<_SERVICE['unblock_all']>[0]) => this.caller({}).unblock_all(parameters);

    getStorageEvents = async (parameters: Parameters<_SERVICE['get_storage_events']>[0]) => this.caller({}).get_storage_events(parameters);

    getStorageEventsSnapshot = async (parameters: Parameters<_SERVICE['get_storage_events_snapshot']>[0]) => this.caller({}).get_storage_events_snapshot(parameters);

    getRunHistory = async (parameters: Parameters<_SERVICE['get_run_history']>[0]) => this.caller({}).get_run_history(parameters);

    getRunReport = async (parameters: Parameters<_SERVICE['get_run_report']>[0]) => this.caller({}).get_run_report(parameters);

    getRunRecords = async (parameters: Parameters<_SERVICE['get_run_records']>[0]) => this.caller({}).get_run_records(parameters);

    activateContract = async (parameters: Parameters<_SERVICE['activate_contract']>[0]) => this.caller({}).activate_contract(parameters);

    setHubUpgradePermission = async (parameters: Parameters<_SERVICE['set_hub_upgrade_permission']>[0]) => this.caller({}).set_hub_upgrade_permission(parameters);

    startRun = async () => this.caller({}).start_run({});

    setFallbackVote = async (parameters: Parameters<_SERVICE['set_fallback_vote']>[0]) => this.caller({}).set_fallback_vote(parameters);
}

export class ContractAnonymousCanister extends Canister<_SERVICE> {
    static create(options: Options) {
        const {service, certifiedService, canisterId} = createServices<_SERVICE>({
            options: {...options, callTransform: undefined, queryTransform: undefined},
            idlFactory,
            certifiedIdlFactory: idlFactory
        });
        return new ContractAnonymousCanister(canisterId, service, certifiedService);
    }

    getContractOwner = async () => this.caller({}).get_contract_owner({});

    getContractCertificate = async () => this.caller({}).get_contract_certificate({});

    getCanisterMetrics = async () => this.caller({}).get_canister_metrics({});

    getCanisterStatus = async () => this.caller({}).get_canister_status();
}
