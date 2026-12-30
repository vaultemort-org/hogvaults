# Hogvaults

Axum server in `src/backend/` built on the vendored `vaultemort` crate. Run `cargo test --locked` before handing off.

```
src/backend/
├── main.rs                   # boot: state, background workers, server
├── routes/                   # HTTP → use case (mod.rs, router.rs, tests/)
├── usecases/<camelCase>/     # mod.rs, main.rs, validator.rs, tests/
├── repositories/<camelCase>/ # mod.rs, main.rs, tests/
└── utils/                    # errors, validation, shared state, external clients, middleware, test_support
```

The examples below use a made-up `renameItem` use case and `item` repository. Replace the names. Keep the shape.

## Data and functions (backend and frontend)

- Prefer plain data objects and standalone functions over object-oriented design. Pass structs or records to functions instead of attaching application behavior to the data.
- In Rust, prefer `persistent_node::delete(&volume_path, &id)` over `node.delete()`. In TypeScript, prefer plain records over classes and inheritance.
- Keep framework integrations such as `IntoResponse`, conversions such as `From`, and associated functions that only construct a value, such as `ApiError::internal`. Keep business logic out of them.

## Rust style

- Write Rust like straightforward TypeScript: descriptive names, simple loops, early returns, and `?`.
- Folder modules (`usecases/*`, `repositories/*`, `routes`) keep all imports in `mod.rs`. Child files start with `use super::*;`. Flat files (`utils/*.rs`) import at the top.
- Separate each stage with a blank line. Skip stages that do not apply.
- Leave a blank line after every `if` block, unless the next line closes the enclosing block.
- Leave a blank line above item-level compiler attributes (`#[cfg(...)]`, `#[allow(...)]`) when another line precedes them.
- Return `Ok(value)`, `Ok(Struct { ... })`, or `Ok(())` for no value.
- Return a struct literal directly inside `Ok`. Assign existing values only. Compute calls, conversions, and conditions first:

```rust
let total = item::count(&params.store_path)?;

Ok(ItemsResponse {
    owner: params.owner,
    total,
})
```

- Bind a call result first, then return it. Keep a one-line binding next to `Ok`:

```rust
let report = checker::run(&params.config, ids).await?;
Ok(report)
```

- Leave a blank line before `Ok` after a multiline binding:

```rust
let saved = store::save(
    &params.store_path,
    params.name,
    params.content,
)
.await?;

Ok(saved)
```

- Use `let ... else` for early exits and plain `for` loops instead of long iterator chains:

```rust
let Some(record) = record else {
    return Ok(None);
};

let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
for (group, id) in pairs {
    groups.entry(group).or_default().push(id);
}
```

- Put helpers at the bottom of a file below a `// support` comment. Support functions are private: no `pub`, `pub(crate)`, or `pub(super)`.
- Comment only non-obvious reasons, in one line above the item:

```rust
// The upstream API returns entries unsorted.
pub fn list(path: &Path) -> Result<Vec<Item>, ApiError> {
```

## Errors

- Every fallible function returns `Result<T, ApiError>`. Variants map to HTTP in `utils/api_error.rs`.
- A use case ends in exactly one of three outcomes:

| Outcome | Raised in | `ApiError` variants |
| --- | --- | --- |
| Success | `main.rs` | none, `Ok(response)` |
| Params error | `validator.rs` | `BadRequest` (400), `Unauthorized` (401) |
| Failure | `main.rs`, repositories, utils | `Internal` (500), `StaleVault` (409), `Provider` (502) |

- Build generic 500 errors with `ApiError::internal(detail)`. Match `ApiError::Internal(_)` in tests.
- `RateLimited` (429) belongs to middleware only.
- User-facing messages are full sentences: `"Item name is required."`. Internal messages start with `failed to` and include the source error.
- Library errors with a `From` impl convert with `?`. Map other errors at the call site:

```rust
let content = fs::read_to_string(&path)
    .map_err(|error| ApiError::internal(format!("failed to read item: {error}")))?;
```

- Tolerate expected absence instead of failing:

```rust
let entries = match fs::read_dir(store_path) {
    Ok(entries) => entries,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(items),
    Err(error) => {
        return Err(ApiError::internal(format!("failed to list items: {error}")));
    }
};
```

## Use cases

- One use case per `usecases/camelCase/` folder. Register its snake_case module in `usecases/mod.rs`.
- Define `UsecaseResult` and the response type in `mod.rs`. Re-export `RawParams` and the entry point.
- A use case exports one public function: its entry point. Everything else stays private to the folder.
- In `main.rs`, use `pub async fn name_usecase(raw_params: RawParams) -> UsecaseResult`.
- Start with `let params = parse_params(raw_params).await?;` followed by a blank line.
- The validator already rejected every bad input. `main.rs` assumes valid params, repeats no checks, and returns only success or failure.
- Tell the story in order: parse params → read data → change data → return `Ok`.
- Move complex steps into named functions below `// support` in the same file.
- Never import or call another use case, including its types. Share code through repositories or utilities.
- Admin access is only known after a sync. Admin validators sync a fresh replica with `vault::sync_to_memory`, check `vault::require_admin` on it, and pass the in-memory `Storage` handle to `main.rs` in `Params` only when `main.rs` reads from it.

`usecases/mod.rs`:

```rust
#[path = "renameItem/mod.rs"]
pub mod rename_item;
```

`usecases/renameItem/mod.rs`:

```rust
mod main;
mod validator;

use std::path::PathBuf;

use serde::Serialize;

use crate::{
    repositories::item::{self, Item},
    utils::{api_error::ApiError, validation},
};
use validator::{Params, parse_params};

pub type UsecaseResult = Result<RenamedItemResponse, ApiError>;
pub use main::rename_item_usecase;
pub use validator::RawParams;

#[derive(Clone, Debug, Serialize)]
pub struct RenamedItemResponse {
    pub id: String,
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
```

When the response is an existing type, alias it: `pub type RenamedItemResponse = Vec<String>;`.

`usecases/renameItem/main.rs`:

```rust
use super::*;

pub async fn rename_item_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let current = item::read(&params.store_path, &params.item_id)?;

    let renamed = rename(&params, current)?;

    Ok(RenamedItemResponse {
        id: renamed.id,
        name: renamed.name,
    })
}

// support
fn rename(params: &Params, current: Item) -> Result<Item, ApiError> {
    let renamed = Item {
        name: params.name.clone(),
        ..current
    };

    item::write(&params.store_path, &renamed)?;

    Ok(renamed)
}
```

## Validators

- Define `RawParams`, `Params`, and `parse_params` in `validator.rs`.
- Check all inputs and access requirements here. Reject invalid requests with a params error.
- Check only. Do not normalize, enrich, transform, or write data.
- `RawParams` is `pub` and mirrors what the route passes. `Params` and `parse_params` are `pub(super)`.
- Check in this order: credentials → access → request fields. Reuse `utils/validation.rs` helpers.
- Keep `validator.rs` in fixed order: `use super::*;` → local allowlist constants (if any) → `RawParams` → `Params` → `parse_params` → `// support`.
- Use `pub(super) async fn parse_params(raw_params: RawParams)` for async use cases so `main.rs` always starts with `let params = parse_params(raw_params).await?;`.
- For signed admin requests, bind `let verified = admin_auth::verify(raw_params.auth, "<action>", &payload)?;` with the action string inline, then sync and call `vault::require_admin`.
- Move shared field checks into `utils/validation.rs` and use-case-specific multi-step checks into private `validate_*` helpers below `// support`.
- Prefer plain structs and `if` checks over tagged enums and single-arm `match` expressions.

`usecases/renameItem/validator.rs`:

```rust
use super::*;

pub struct RawParams {
    pub token: Option<String>,
    pub store_path: PathBuf,
    pub item_id: String,
    pub name: String,
}

pub(super) struct Params {
    pub store_path: PathBuf,
    pub item_id: String,
    pub name: String,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, ApiError> {
    let token = validation::required_token(raw_params.token)?;
    item::require_owner(&raw_params.store_path, &raw_params.item_id, &token)?;

    if raw_params.name.is_empty() {
        return Err(ApiError::BadRequest("Item name is required.".to_owned()));
    }

    Ok(Params {
        store_path: raw_params.store_path,
        item_id: raw_params.item_id,
        name: raw_params.name,
    })
}
```

## Repositories

- Use a singular camelCase folder per repository (e.g. `repositories/agent/`, `repositories/persistentNode/`). Register its snake_case module in `repositories/mod.rs`. Use `#[path = "camelCase/mod.rs"]` only when the folder name differs from the module name.
- Keep only module declarations, imports, repository-owned types, public re-exports, and test registration in `mod.rs` — no constants, values, or functions. Put constants in `main.rs` or a dedicated private file. Put test-only imports inside its `#[cfg(test)] mod tests` block.
- Implement public data operations in `main.rs`. Keep private helpers below `// support` in that file.
- Use cases may import repository functions and types. Repositories must not depend on use cases or their types.
- Hide storage and network details behind data-oriented functions.
- Call `vaultemort` directly from repositories and utils; there is no adapter layer.
- Read data → change data → return `Ok`. Use the same spacing and return rules as use cases.
- Take borrowed inputs (`&Path`, `&str`). Return plain structs or `Option` for missing data.
- Write files through `storage::write_atomic` with explicit permissions.

`repositories/mod.rs`:

```rust
pub mod item;
#[path = "persistentNode/mod.rs"]
pub mod persistent_node;
```

`repositories/item/mod.rs`:

```rust
mod main;

use std::{fs, path::Path};

use crate::utils::{api_error::ApiError, storage};


pub use main::{read, write};

pub struct Item {
    pub id: String,
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod read;
    mod write;
}
```

`repositories/item/main.rs`:

```rust
use super::*;

const NAME_FILE: &str = "name";

pub fn read(store_path: &Path, id: &str) -> Result<Item, ApiError> {
    let path = store_path.join(id).join(NAME_FILE);

    let name = fs::read_to_string(&path)
        .map_err(|error| ApiError::internal(format!("failed to read item: {error}")))?;

    let id = id.to_owned();

    Ok(Item { id, name })
}

pub fn write(store_path: &Path, item: &Item) -> Result<(), ApiError> {
    let path = store_path.join(&item.id).join(NAME_FILE);

    storage::write_atomic(&path, item.name.as_bytes(), 0o600)?;

    Ok(())
}
```

## Routes

- Define request structs in `routes/mod.rs`. In `build_router`, register `/api` endpoints before `.route_layer(...)`. Add `/health` and the frontend fallback afterward.
- Keep handlers under `// routes` in `routes/router.rs`. Match the use case name.
- Extract `State`, headers, and `Path` as needed. Put `Json(body)` last.
- Bind `let token = extract_token(&headers);` before building `RawParams` from the token, request fields, and required state only.
- Call one use case with `.await?`. No validation, business logic, or repository calls in handlers.
- Return `Ok(Json(response))` or `Ok(StatusCode::NO_CONTENT)`. Let `ApiError` map errors to HTTP.
- Keep shared HTTP helpers under `// support` and cross-cutting policies in middleware.
- Mark optional body flags with `#[serde(default)]`.

`routes/mod.rs` (add the use case to the existing `crate::usecases::{...}` import):

```rust
rename_item::{self, RenamedItemResponse},

#[derive(Deserialize)]
struct RenameItemRequest {
    name: String,
}
```

`routes/router.rs`:

```rust
.route("/api/items/{id}/name", post(rename_item_usecase))
```

```rust
async fn rename_item_usecase(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(item_id): Path<String>,
    Json(body): Json<RenameItemRequest>,
) -> Result<Json<RenamedItemResponse>, ApiError> {
    let token = extract_token(&headers);

    let response = rename_item::rename_item_usecase(rename_item::RawParams {
        token,
        store_path: state.store_path,
        item_id,
        name: body.name,
    })
    .await?;

    Ok(Json(response))
}
```

## Tests

- Keep tests in each component’s `tests/` folder. Cover every success, rejection, and failure path.
- Split use case tests into `usecase.rs` and `validator.rs`. Mirror other module names under `tests/`.
- Group scenarios in `when_...` modules. Name tests `it_...` and reuse `utils::test_support` fixtures.
- Put repository scenarios in `repositories/<camelCase>/tests/<public_function>.rs` (e.g. `item/tests/read.rs`). Start each file with `use super::*;` and group scenarios under `when_...`.
- Nest utility tests in a module per function, then `when_...`.
- Exercise private helpers through public functions. Do not expose helpers or register special test modules to test them directly.
- Arrange → act → assert, each separated by a blank line.
- Assert results and side effects. Exercise routes through `build_router` and check HTTP status and body.
