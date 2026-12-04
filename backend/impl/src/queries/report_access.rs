use contract_canister_api::types::report::{ReportReadError, ReportResponse};

use crate::{components::Settings, model::runs::RunsStorage};

pub fn read<T>(
    run_id: Option<u64>,
    reader: impl FnOnce(&RunsStorage, &Settings) -> Result<T, ReportReadError>,
) -> ReportResponse<T> {
    crate::read_state(|state| {
        let env = state.get_env();
        let model = state.get_model();
        let result = (|| {
            model.authorized_storage(env.ic.get_caller())?;
            let runs = model.get_runs();
            if let Some(run_id) = run_id {
                if runs.is_evicted(run_id) {
                    return Err(ReportReadError::RunEvicted);
                }
                let card = runs.get(run_id).ok_or(ReportReadError::RunNotFound)?;
                if card.finished.is_none() {
                    return Err(ReportReadError::ReportNotFinished);
                }
            }
            reader(runs, &env.settings)
        })();
        match result {
            Ok(value) => ReportResponse::Ok(value),
            Err(error) => ReportResponse::Err(error),
        }
    })
}

pub fn validate_count(count: u64, settings: &Settings) -> Result<(), ReportReadError> {
    if count == 0 || count > settings.report_max_records_per_page {
        Err(ReportReadError::InvalidPage {
            max_count: settings.report_max_records_per_page,
        })
    } else {
        Ok(())
    }
}
