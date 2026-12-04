use ic_cdk_macros::query;
use ic_http_certification::{HttpRequest, HttpResponse};

#[query]
fn http_request(request: HttpRequest) -> HttpResponse<'static> {
    common_embed_assets::serve_asset(&request)
}
