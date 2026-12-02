//! Translated from upstream `src/Features/SupportPagination/UnitTest.php`.
//!
//! Upstream's `WithPagination` is a `paginators: Paginators` field and the `pagination` flag.
//! Where upstream reads the page through an Eloquent paginator inside a computed property, the
//! component here reads `self.paginators.page()` in `rendering`: this crate's tests have no
//! database, and a paginator of the framework is given its page by the component anyway.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::Paginators;
use livewire::testing::{test as livewire, test_with_query};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `ComponentWithPaginationStub`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithPaginationStub {
    paginators: Paginators,
}

#[livewire::component(pagination)]
impl ComponentWithPaginationStub {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous class of `test_next_page_uses_current_page_when_not_yet_initialized`.
#[derive(Default, Serialize, Deserialize)]
struct NextPageInMount {
    paginators: Paginators,
}

#[livewire::component(pagination)]
impl NextPageInMount {
    fn mount(&mut self) {
        self.paginators.next_page("page");
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous class of `test_previous_page_uses_current_page_when_not_yet_initialized`.
#[derive(Default, Serialize, Deserialize)]
struct PreviousPageInMount {
    paginators: Paginators,
}

#[livewire::component(pagination)]
impl PreviousPageInMount {
    fn mount(&mut self) {
        self.paginators.previous_page("page");
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentExposingResolvedPageStub`. `resolvedPage` is upstream's
/// `$paginator->currentPage()`, `pageFromGetter` its `$this->getPage()`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentExposingResolvedPageStub {
    paginators: Paginators,
    resolved_page: u64,
    page_from_getter: Value,
}

#[livewire::component(pagination)]
impl ComponentExposingResolvedPageStub {
    fn rendering(&mut self) {
        self.resolved_page = self.paginators.page();
        self.page_from_getter = json!(self.paginators.get_page("page"));
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous class of
/// `test_calling_pagination_get_page_before_paginate_method_resolve_the_correct_page_number_in_first_visit_or_after_reload`.
#[derive(Serialize, Deserialize)]
struct PageReadBeforePaginating {
    paginators: Paginators,
    page: u64,
}

impl Default for PageReadBeforePaginating {
    fn default() -> Self {
        Self { paginators: Paginators::default(), page: 1 }
    }
}

#[livewire::component(pagination)]
impl PageReadBeforePaginating {
    fn rendering(&mut self) {
        self.page = self.paginators.page();
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_can_navigate_to_previous_page
#[laravel::test(app = create)]
async fn can_navigate_to_previous_page(_app: Application) -> Result<()> {
    livewire(ComponentWithPaginationStub::default())
        .await?
        .set("paginators.page", 2)
        .await?
        .call("previousPage", [])
        .await?
        .assert_set("paginators.page", 1);

    Ok(())
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_can_navigate_to_next_page
#[laravel::test(app = create)]
async fn can_navigate_to_next_page(_app: Application) -> Result<()> {
    livewire(ComponentWithPaginationStub::default()).await?.call("nextPage", []).await?.assert_set("paginators.page", 2);

    Ok(())
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_can_navigate_to_specific_page
#[laravel::test(app = create)]
async fn can_navigate_to_specific_page(_app: Application) -> Result<()> {
    livewire(ComponentWithPaginationStub::default()).await?.call("gotoPage", [json!(5)]).await?.assert_set("paginators.page", 5);

    Ok(())
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_previous_page_cannot_be_less_than_one
#[laravel::test(app = create)]
async fn previous_page_cannot_be_less_than_one(_app: Application) -> Result<()> {
    livewire(ComponentWithPaginationStub::default()).await?.call("previousPage", []).await?.assert_set("paginators.page", 1);

    Ok(())
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_next_page_uses_current_page_when_not_yet_initialized
#[laravel::test(app = create)]
async fn next_page_uses_current_page_when_not_yet_initialized(_app: Application) -> Result<()> {
    test_with_query(NextPageInMount::default(), "page=3").await?.assert_set("paginators.page", 4);

    Ok(())
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_previous_page_uses_current_page_when_not_yet_initialized
#[laravel::test(app = create)]
async fn previous_page_uses_current_page_when_not_yet_initialized(_app: Application) -> Result<()> {
    test_with_query(PreviousPageInMount::default(), "page=3").await?.assert_set("paginators.page", 2);

    Ok(())
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_double_page_value_should_be_casted_to_int
#[laravel::test(app = create)]
async fn double_page_value_should_be_casted_to_int(_app: Application) -> Result<()> {
    livewire(ComponentWithPaginationStub::default()).await?.call("gotoPage", [json!(2.5)]).await?.assert_set("paginators.page", 2);

    Ok(())
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_invalid_page_query_string_falls_back_to_first_page
#[laravel::test(app = create)]
async fn invalid_page_query_string_falls_back_to_first_page(_app: Application) -> Result<()> {
    // The first overflows PHP's integers upstream; here it is above `pagination::MAX_PAGE`.
    let cases = ["12123123123213123123213", "not-a-number", "0", "-3"];

    for value in cases {
        test_with_query(ComponentExposingResolvedPageStub::default(), &format!("page={value}"))
            .await?
            .assert_set("resolvedPage", 1)
            .assert_set("pageFromGetter", 1)
            .assert_set("paginators.page", 1);
    }

    Ok(())
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_valid_page_query_string_resolves_to_int
#[laravel::test(app = create)]
async fn valid_page_query_string_resolves_to_int(_app: Application) -> Result<()> {
    test_with_query(ComponentExposingResolvedPageStub::default(), "page=3")
        .await?
        .assert_set("resolvedPage", 3)
        .assert_set("pageFromGetter", 3)
        .assert_set("paginators.page", 3);

    Ok(())
}

// upstream: src/Features/SupportPagination/UnitTest.php :: test_calling_pagination_getPage_before_paginate_method_resolve_the_correct_page_number_in_first_visit_or_after_reload
#[laravel::test(app = create)]
async fn calling_pagination_get_page_before_paginate_method_resolve_the_correct_page_number_in_first_visit_or_after_reload(
    _app: Application,
) -> Result<()> {
    test_with_query(PageReadBeforePaginating::default(), "page=5")
        .await?
        .assert_set("page", 5)
        .assert_set("paginators.page", 5)
        .call("gotoPage", [json!(3)])
        .await?
        .assert_set("page", 3)
        .assert_set("paginators.page", 3);

    Ok(())
}

/// Not upstream. The cases of `test_invalid_page_query_string_falls_back_to_first_page` that
/// work, and more of what a URL can carry.
#[laravel::test(app = create)]
async fn pages_in_the_url_that_are_not_pages_fall_back_to_the_first(_app: Application) -> Result<()> {
    for query in ["page=not-a-number", "page=0", "page=-3", "page=", "page=0x10", "page=inf", "page=NaN", "page=1e400", "page[]=2", "page[a]=2"] {
        test_with_query(ComponentExposingResolvedPageStub::default(), query)
            .await?
            .assert_set("resolvedPage", 1)
            .assert_set("pageFromGetter", 1)
            .assert_set("paginators.page", 1);
    }

    Ok(())
}

/// Not upstream. `gotoPage` and `wire:model` on the page take whatever the browser sends.
#[laravel::test(app = create)]
async fn pages_from_the_browser_that_are_not_pages_fall_back_to_the_first(_app: Application) -> Result<()> {
    for page in [json!(-1), json!(0), json!(-2.5), json!("abc"), json!([3]), json!({ "a": 3 }), json!(null), json!(true)] {
        livewire(ComponentWithPaginationStub::default()).await?.call("gotoPage", [page.clone()]).await?.assert_set("paginators.page", 1);
        livewire(ComponentWithPaginationStub::default()).await?.set("paginators.page", page).await?.assert_set("paginators.page", 1);
    }
    livewire(ComponentWithPaginationStub::default()).await?.call("gotoPage", [json!("7")]).await?.assert_set("paginators.page", 7);

    // The map of pages itself can't be replaced by something that is not a map.
    for value in [json!(5), json!("x"), json!([1, 2]), json!(null)] {
        let outcome = livewire(ComponentWithPaginationStub::default()).await?.set("paginators", value).await;
        assert!(outcome.is_err_and(|error| error.status() == 422));
    }

    Ok(())
}

/// Not upstream. Every list of a component has a page of its own; the name is the last
/// parameter of the call.
#[laravel::test(app = create)]
async fn named_paginators_move_independently(_app: Application) -> Result<()> {
    livewire(ComponentWithPaginationStub::default())
        .await?
        .call("nextPage", [json!("comments")])
        .await?
        .call("gotoPage", [json!(4), json!("posts")])
        .await?
        .call("setPage", [json!(9)])
        .await?
        .call("previousPage", [json!("posts")])
        .await?
        .assert_set("paginators", json!({ "comments": 2, "page": 9, "posts": 3 }))
        .call("resetPage", [json!("posts")])
        .await?
        .assert_set("paginators", json!({ "comments": 2, "page": 9, "posts": 1 }));

    Ok(())
}

/// Not upstream. A page above `pagination::MAX_PAGE` is not a page, and the last page has no
/// next one.
#[laravel::test(app = create)]
async fn pages_stop_at_the_largest_a_paginator_takes(_app: Application) -> Result<()> {
    let largest = livewire::pagination::MAX_PAGE;

    for page in [json!(1e30), json!(largest + 1), json!(u64::MAX), json!("4294967296")] {
        livewire(ComponentWithPaginationStub::default()).await?.call("gotoPage", [page.clone()]).await?.assert_set("paginators.page", 1);
        livewire(ComponentWithPaginationStub::default()).await?.set("paginators.page", page).await?.assert_set("paginators.page", 1);
    }
    test_with_query(ComponentWithPaginationStub::default(), "page=4294967296").await?.assert_set("paginators.page", 1);

    test_with_query(ComponentWithPaginationStub::default(), "page=4294967295")
        .await?
        .assert_set("paginators.page", largest)
        .call("nextPage", [])
        .await?
        .assert_set("paginators.page", largest)
        .call("previousPage", [])
        .await?
        .assert_set("paginators.page", largest - 1);

    Ok(())
}

/// Not upstream, and failing: a known gap without an upstream unit test. Upstream keeps every
/// paginator in the URL under its own name (`paginators.comments` as `?comments=`); here only
/// `page` is, so a named paginator starts at 1 whatever the URL says.
#[laravel::test(app = create)]
#[ignore = "known gap: named paginators are not read from or written to the URL"]
async fn named_paginators_are_kept_in_the_url(_app: Application) -> Result<()> {
    let component = test_with_query(ComponentWithPaginationStub::default(), "comments=4").await?.call("nextPage", [json!("comments")]).await?;

    component.assert_set("paginators.comments", 5);

    Ok(())
}
