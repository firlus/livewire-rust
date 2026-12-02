//! Translated from upstream `src/Tests/QueryParamsUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::Url;
use livewire::testing::{test as livewire, test_with_query};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `QueryParamsComponent`, whose `mount()` reads `request('name')`. A component here cannot
/// reach the request's query string from `mount`, so the property is tracked in the URL instead.
#[derive(Default, Serialize, Deserialize)]
struct QueryParamsComponent {
    name: Value,
}

#[livewire::component(url = [Url::new("name")])]
impl QueryParamsComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Tests/QueryParamsUnitTest.php :: test_it_sets_name_from_query_params
#[laravel::test(app = create)]
async fn it_sets_name_from_query_params(_app: Application) -> Result<()> {
    let name = "Livewire";

    test_with_query(QueryParamsComponent::default(), &format!("name={name}")).await?.assert_set("name", name);

    Ok(())
}

// upstream: src/Tests/QueryParamsUnitTest.php :: test_it_does_not_set_name_when_no_query_params_are_provided
#[laravel::test(app = create)]
async fn it_does_not_set_name_when_no_query_params_are_provided(_app: Application) -> Result<()> {
    livewire(QueryParamsComponent::default()).await?.assert_set("name", Value::Null);

    Ok(())
}
