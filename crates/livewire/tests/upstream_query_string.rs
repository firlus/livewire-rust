//! Translated from upstream `src/Features/SupportQueryString/UnitTest.php`.
//!
//! Upstream passes PHP values to `withQueryParams`; here a test mounts with the query string a
//! browser would send, so `'[123]'` is `search=%5B123%5D` and `['fake']` is `search[]=fake`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::Url;
use livewire::testing::{test as livewire, test_with_query};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::common::create;

/// PHP: the anonymous class of `test_can_track_properties_in_the_url`.
#[derive(Serialize, Deserialize)]
struct TracksCount {
    count: i64,
}

#[livewire::component(url = [Url::new("count")])]
impl TracksCount {
    pub fn increment(&mut self) {
        self.count += 1;
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous class of `test_noexist_query_parameter_is_allowed_value`.
#[derive(Default, Serialize, Deserialize)]
struct ExistsAndNoexists {
    exists: Value,
    noexists: Value,
}

#[livewire::component(url = [Url::new("exists"), Url::new("noexists")])]
impl ExistsAndNoexists {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public ?string $search;`, and the same property listed in `queryString()`.
#[derive(Default, Serialize, Deserialize)]
struct NullableSearch {
    search: Option<String>,
}

#[livewire::component(url = [Url::new("search")])]
impl NullableSearch {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `string|array|null`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum TextOrArray {
    Text(String),
    List(Vec<Value>),
    Map(Map<String, Value>),
}

/// PHP: `#[BaseUrl] public string|array|null $search;`.
#[derive(Default, Serialize, Deserialize)]
struct UnionSearch {
    search: Option<TextOrArray>,
}

#[livewire::component(url = [Url::new("search")])]
impl UnionSearch {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public $filters = [];`.
#[derive(Serialize, Deserialize)]
struct UntypedFilters {
    filters: Value,
}

#[livewire::component(url = [Url::new("filters")])]
impl UntypedFilters {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public string $filter = '';`.
#[derive(Default, Serialize, Deserialize)]
struct StringFilter {
    filter: String,
}

#[livewire::component(url = [Url::new("filter")])]
impl StringFilter {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public $value;`.
#[derive(Default, Serialize, Deserialize)]
struct UntypedValue {
    value: Value,
}

#[livewire::component(url = [Url::new("value")])]
impl UntypedValue {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public string $search = '';`.
#[derive(Default, Serialize, Deserialize)]
struct StringSearch {
    search: String,
}

#[livewire::component(url = [Url::new("search")])]
impl StringSearch {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public int $page = 1;`.
#[derive(Serialize, Deserialize)]
struct IntPage {
    page: i64,
}

#[livewire::component(url = [Url::new("page")])]
impl IntPage {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `string|int`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum TextOrInt {
    Int(i64),
    Text(String),
}

/// PHP: `#[BaseUrl] public string|int $test = '';`.
#[derive(Serialize, Deserialize)]
struct UnionWithoutArray {
    test: TextOrInt,
}

#[livewire::component(url = [Url::new("test")])]
impl UnionWithoutArray {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public array $filters = [];`.
#[derive(Default, Serialize, Deserialize)]
struct ArrayFilters {
    filters: Map<String, Value>,
}

#[livewire::component(url = [Url::new("filters")])]
impl ArrayFilters {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public string|array $test = '';`.
#[derive(Serialize, Deserialize)]
struct UnionWithArray {
    test: TextOrArray,
}

#[livewire::component(url = [Url::new("test")])]
impl UnionWithArray {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public $tableSearch;`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UntypedTableSearch {
    table_search: Value,
}

#[livewire::component(url = [Url::new("tableSearch")])]
impl UntypedTableSearch {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl] public $search = '';`, and the same property with `#[Url]`.
#[derive(Serialize, Deserialize)]
struct UntypedSearchHoldingText {
    search: Value,
}

impl Default for UntypedSearchHoldingText {
    fn default() -> Self {
        Self { search: json!("") }
    }
}

#[livewire::component(url = [Url::new("search")])]
impl UntypedSearchHoldingText {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `#[BaseUrl(as: 'form.search')] public string $search = 'default';`.
#[derive(Serialize, Deserialize)]
struct NestedAliasSearch {
    search: String,
}

impl Default for NestedAliasSearch {
    fn default() -> Self {
        Self { search: "default".to_owned() }
    }
}

#[livewire::component(url = [Url::new("search").alias("form.search")])]
impl NestedAliasSearch {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_can_track_properties_in_the_url
#[laravel::test(app = create)]
async fn can_track_properties_in_the_url(_app: Application) -> Result<()> {
    let component = livewire(TracksCount { count: 1 }).await?;

    assert!(component.effects().get("url").is_some());

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_noexist_query_parameter_is_allowed_value
#[laravel::test(app = create)]
async fn noexist_query_parameter_is_allowed_value(_app: Application) -> Result<()> {
    // Upstream also asks the attribute objects what they read from the query string; there are
    // no such objects here, so only the properties are checked. Upstream compares the untouched
    // property loosely with `''`; it is null.
    test_with_query(ExistsAndNoexists::default(), "exists=noexist").await?.assert_set("exists", "noexist").assert_set("noexists", Value::Null);

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_structured_strings_are_preserved_for_uninitialized_nullable_string_properties
#[laravel::test(app = create)]
async fn structured_strings_are_preserved_for_uninitialized_nullable_string_properties(_app: Application) -> Result<()> {
    test_with_query(NullableSearch::default(), "search=%5B123%5D").await?.assert_set("search", "[123]");

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_structured_strings_are_preserved_for_legacy_query_string_properties
#[laravel::test(app = create)]
async fn structured_strings_are_preserved_for_legacy_query_string_properties(_app: Application) -> Result<()> {
    // The legacy `queryString()` method is `url = [...]` here, as the attribute is.
    test_with_query(NullableSearch::default(), "search=%5B123%5D").await?.assert_set("search", "[123]");

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_structured_values_are_decoded_when_a_union_type_accepts_arrays
#[laravel::test(app = create)]
async fn structured_values_are_decoded_when_a_union_type_accepts_arrays(_app: Application) -> Result<()> {
    // `{"id":123}`
    let component = test_with_query(UnionSearch::default(), "search=%7B%22id%22%3A123%7D").await?.assert_set("search", json!({ "id": 123 }));

    assert!(matches!(component.instance().search, Some(TextOrArray::Map(_))));

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_bracketed_query_string_arrays_remain_arrays_when_a_union_type_accepts_them
#[laravel::test(app = create)]
async fn bracketed_query_string_arrays_remain_arrays_when_a_union_type_accepts_them(_app: Application) -> Result<()> {
    // Upstream hands PHP the integer 123; a query string only carries text.
    test_with_query(UnionSearch::default(), "search[]=123").await?.assert_set("search", ["123"]);

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_large_numbers_in_arrays_are_preserved_from_query_string
#[laravel::test(app = create)]
async fn large_numbers_in_arrays_are_preserved_from_query_string(_app: Application) -> Result<()> {
    test_with_query(UntypedFilters { filters: json!([]) }, "filters[id]=74350194073086909398128&filters[status]=active")
        .await?
        .assert_set("filters.id", "74350194073086909398128")
        .assert_set("filters.status", "active");

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_scientific_notation_strings_are_preserved_from_query_string
#[laravel::test(app = create)]
async fn scientific_notation_strings_are_preserved_from_query_string(_app: Application) -> Result<()> {
    test_with_query(StringFilter::default(), "filter=123456e7890").await?.assert_set("filter", "123456e7890");

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_negative_scientific_notation_strings_are_preserved_from_query_string
#[laravel::test(app = create)]
async fn negative_scientific_notation_strings_are_preserved_from_query_string(_app: Application) -> Result<()> {
    test_with_query(StringFilter::default(), "filter=-123456e7890").await?.assert_set("filter", "-123456e7890");

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_small_scientific_notation_values_still_decode_correctly
#[laravel::test(app = create)]
async fn small_scientific_notation_values_still_decode_correctly(_app: Application) -> Result<()> {
    // The number is kept as it was written (`1e+2` in the snapshot), so it is compared as a float.
    test_with_query(UntypedValue::default(), "value=1e2").await?.assert_set_where("value", |value| value.is_f64() && value.as_f64() == Some(100.0));

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_array_value_for_string_property_is_silently_ignored
#[laravel::test(app = create)]
async fn array_value_for_string_property_is_silently_ignored(_app: Application) -> Result<()> {
    test_with_query(StringSearch::default(), "search[]=fake").await?.assert_status(200).assert_set("search", "");

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_array_value_for_int_property_is_silently_ignored
#[laravel::test(app = create)]
async fn array_value_for_int_property_is_silently_ignored(_app: Application) -> Result<()> {
    test_with_query(IntPage { page: 1 }, "page[]=fake").await?.assert_status(200).assert_set("page", 1);

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_array_value_for_union_typed_property_without_array_is_silently_ignored
#[laravel::test(app = create)]
async fn array_value_for_union_typed_property_without_array_is_silently_ignored(_app: Application) -> Result<()> {
    let component = test_with_query(UnionWithoutArray { test: TextOrInt::Text(String::new()) }, "test[]=fake").await?.assert_status(200);

    assert_eq!(component.instance().test, TextOrInt::Text(String::new()));

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_array_value_for_array_typed_property_is_allowed
#[laravel::test(app = create)]
async fn array_value_for_array_typed_property_is_allowed(_app: Application) -> Result<()> {
    test_with_query(ArrayFilters::default(), "filters[status]=active").await?.assert_status(200).assert_set("filters", json!({ "status": "active" }));

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_array_value_for_union_typed_property_with_array_is_allowed
#[laravel::test(app = create)]
async fn array_value_for_union_typed_property_with_array_is_allowed(_app: Application) -> Result<()> {
    let component = test_with_query(UnionWithArray { test: TextOrArray::Text(String::new()) }, "test[]=foo").await?.assert_status(200);

    assert_eq!(component.instance().test, TextOrArray::List(vec![json!("foo")]));

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_valid_string_value_for_string_property_still_works
#[laravel::test(app = create)]
async fn valid_string_value_for_string_property_still_works(_app: Application) -> Result<()> {
    test_with_query(StringSearch::default(), "search=hello").await?.assert_status(200).assert_set("search", "hello");

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_nested_query_parameter_is_retrieved_from_referer_on_subsequent_request
#[laravel::test(app = create)]
async fn nested_query_parameter_is_retrieved_from_referer_on_subsequent_request(_app: Application) -> Result<()> {
    // There is no attribute object to ask; what reads a URL's query here is `parse_query`,
    // which nests `form[search]` so that `form.search` can be looked up in it.
    let (_, query) = "http://localhost/?form[search]=hello".split_once('?').expect("the URL has a query");
    let query = Value::Object(livewire::parse_query(query));

    assert_eq!(query.pointer("/form/search"), Some(&json!("hello")));

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_large_numbers_are_preserved_from_query_string
#[laravel::test(app = create)]
async fn large_numbers_are_preserved_from_query_string(_app: Application) -> Result<()> {
    let large_number = "74350194073086909398128";

    let component = test_with_query(UntypedTableSearch::default(), &format!("tableSearch={large_number}")).await?;

    assert_eq!(component.instance().table_search, json!(large_number));

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_structured_strings_are_preserved_from_query_string
#[laravel::test(app = create)]
async fn structured_strings_are_preserved_from_query_string(_app: Application) -> Result<()> {
    let component = test_with_query(UntypedSearchHoldingText::default(), "search=%5B123%5D").await?;

    assert_eq!(component.instance().search, json!("[123]"));

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_structured_strings_are_preserved_by_the_public_url_attribute
#[laravel::test(app = create)]
async fn structured_strings_are_preserved_by_the_public_url_attribute(_app: Application) -> Result<()> {
    let component = test_with_query(UntypedSearchHoldingText::default(), "search=%5B123%5D").await?;

    assert_eq!(component.instance().search, json!("[123]"));

    Ok(())
}

// upstream: src/Features/SupportQueryString/UnitTest.php :: test_nested_query_parameter_without_value_is_handled_correctly
#[laravel::test(app = create)]
async fn nested_query_parameter_without_value_is_handled_correctly(_app: Application) -> Result<()> {
    let component = test_with_query(NestedAliasSearch::default(), "form[search]=").await?.assert_status(200);

    assert_eq!(component.instance().search, "");

    Ok(())
}
