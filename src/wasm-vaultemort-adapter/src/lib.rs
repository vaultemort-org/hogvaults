mod repositories;
mod usecases;
mod utils;

use js_sys::Function;
use wasm_bindgen::prelude::*;

use crate::{
    usecases::{
        check_nodes_status, fetch_vault, generate_member, get_member_id, issue_provider_token,
        publish_changes, read_active_vault, reconnect_node, revoke_provider_token,
        sign_admin_request, start_node, stop_node,
    },
    utils::{external_http, wasm_error::to_js_json},
};

#[wasm_bindgen]
pub async fn start_node(token: String, peer_ids_json: String) -> Result<String, JsValue> {
    let result = start_node::start_node_usecase(start_node::RawParams {
        token,
        peer_ids_json,
    })
    .await;

    to_js_json(result)
}

#[wasm_bindgen]
pub async fn stop_node() -> Result<String, JsValue> {
    let result = stop_node::stop_node_usecase().await;
    to_js_json(result)
}

#[wasm_bindgen]
pub async fn reconnect_node() -> Result<String, JsValue> {
    let result = reconnect_node::reconnect_node_usecase().await;
    to_js_json(result)
}

#[wasm_bindgen]
pub async fn read_active_vault(token: String) -> Result<String, JsValue> {
    let result =
        read_active_vault::read_active_vault_usecase(read_active_vault::RawParams { token }).await;

    to_js_json(result)
}

#[wasm_bindgen]
pub async fn fetch_vault(token: String, peer_ids_json: String) -> Result<String, JsValue> {
    let result = fetch_vault::fetch_vault_usecase(fetch_vault::RawParams {
        token,
        peer_ids_json,
    })
    .await;

    to_js_json(result)
}

#[wasm_bindgen]
pub async fn publish_changes(
    token: String,
    peer_ids_json: String,
    expected_admins_version: u64,
    expected_version: u64,
    operations_json: String,
) -> Result<String, JsValue> {
    let result = publish_changes::publish_changes_usecase(publish_changes::RawParams {
        token,
        peer_ids_json,
        expected_admins_version,
        expected_version,
        operations_json,
    })
    .await;

    to_js_json(result)
}

#[wasm_bindgen]
pub async fn generate_member(
    token: String,
    peer_with_admin: bool,
    peer_with_persistent_nodes: bool,
    persistent_node_ids_json: String,
) -> Result<String, JsValue> {
    let result = generate_member::generate_member_usecase(generate_member::RawParams {
        token,
        peer_with_admin,
        peer_with_persistent_nodes,
        persistent_node_ids_json,
    })
    .await;

    to_js_json(result)
}

#[wasm_bindgen]
pub fn sign_admin_request(
    token: String,
    action: String,
    payload: String,
    extra_peers_json: String,
) -> Result<String, JsValue> {
    let result = sign_admin_request::sign_admin_request_usecase(sign_admin_request::RawParams {
        token,
        action,
        payload,
        extra_peers_json,
    });

    to_js_json(result)
}

#[wasm_bindgen]
pub fn member_id(token: String) -> Result<String, JsValue> {
    let result = get_member_id::get_member_id_usecase(get_member_id::RawParams { token });
    to_js_json(result)
}

#[wasm_bindgen]
pub async fn check_nodes_status(token: String, node_ids_json: String) -> Result<String, JsValue> {
    let result = check_nodes_status::check_nodes_status_usecase(check_nodes_status::RawParams {
        token,
        node_ids_json,
    })
    .await;

    to_js_json(result)
}

#[wasm_bindgen]
pub async fn issue_provider_token(
    request_json: String,
    send_http: Function,
) -> Result<String, JsValue> {
    let send = external_http::from_js_function(send_http);

    let result =
        issue_provider_token::issue_provider_token_usecase(issue_provider_token::RawParams {
            request_json,
            send,
        })
        .await;

    to_js_json(result)
}

#[wasm_bindgen]
pub async fn revoke_provider_token(
    request_json: String,
    send_http: Function,
) -> Result<String, JsValue> {
    let send = external_http::from_js_function(send_http);

    let result =
        revoke_provider_token::revoke_provider_token_usecase(revoke_provider_token::RawParams {
            request_json,
            send,
        })
        .await;

    to_js_json(result)
}
