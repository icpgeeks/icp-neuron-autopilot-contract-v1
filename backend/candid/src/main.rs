use icgeek_candid_gen::*;

fn main() {
    generate_init_candid_method!(common_contract_api, init_contract);
    generate_query_candid_method!(common_canister_api, get_canister_metrics);
    generate_query_candid_method!(contract_canister_api, get_storage_information_query);
    generate_query_candid_method!(contract_canister_api, get_storage_events);
    generate_query_candid_method!(contract_canister_api, get_storage_events_snapshot);
    generate_query_candid_method!(contract_canister_api, get_run_history);
    generate_query_candid_method!(contract_canister_api, get_run_report);
    generate_query_candid_method!(contract_canister_api, get_run_records);
    generate_query_candid_method!(contract_canister_api, get_run_record);
    generate_update_candid_method!(common_canister_api, get_canister_status, None);
    generate_update_candid_method!(common_contract_api, get_contract_owner);
    generate_update_candid_method!(common_contract_api, get_contract_certificate);
    generate_update_candid_method!(common_contract_api, activate_contract);
    generate_update_candid_method!(contract_canister_api, set_hub_upgrade_permission);
    generate_update_candid_method!(contract_canister_api, get_storage_information);
    generate_update_candid_method!(contract_canister_api, find_neurons);
    generate_update_candid_method!(contract_canister_api, connect_neuron);
    generate_update_candid_method!(contract_canister_api, disconnect_neuron);
    generate_update_candid_method!(contract_canister_api, block_neuron);
    generate_update_candid_method!(contract_canister_api, unblock_neuron);
    generate_update_candid_method!(contract_canister_api, connect_all);
    generate_update_candid_method!(contract_canister_api, disconnect_all);
    generate_update_candid_method!(contract_canister_api, unblock_all);
    generate_update_candid_method!(contract_canister_api, get_neuron_ids);
    generate_update_candid_method!(contract_canister_api, get_neuron_properties);
    generate_update_candid_method!(contract_canister_api, start_run);
    generate_update_candid_method!(contract_canister_api, set_fallback_vote);

    candid::export_service!();
    print!("{}", __export_service());
}
