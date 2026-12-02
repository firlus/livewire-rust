//! File uploads: through the harness, and through the three steps the browser takes.

use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::{LivewireServiceProvider, TemporaryUpload};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Default, Serialize, Deserialize)]
struct Profile {
    photo: Option<TemporaryUpload>,
    documents: Vec<TemporaryUpload>,
    stored_at: Option<String>,
}

#[livewire::component(name = "profile")]
impl Profile {
    pub async fn save(&mut self) -> laravel::Result<()> {
        if let Some(photo) = &self.photo {
            self.stored_at = Some(photo.store_as("avatars", "me.png").await?);
        }
        Ok(())
    }

    pub fn check(&mut self) -> laravel::Result<()> {
        livewire::validate_with(self, livewire::Rules::new().field("photo", "required|image|mimes:png|max:1|dimensions:max_width=2"))?;
        Ok(())
    }

    fn render(&self) -> Html {
        let name = self.photo.as_ref().map(TemporaryUpload::client_name).unwrap_or_default();
        Html::raw(format!("<div>Photo: {} Documents: {}</div>", livewire::escape(&name), self.documents.len()))
    }
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<Profile>());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/profile", async || -> laravel::Result<Html> {
                    Ok(Html::raw(format!("<html><body>{}</body></html>", livewire::mount(Profile::default()).await?)))
                });
            });
        })
        .create()
}

fn snapshot_in(page: &str) -> String {
    let start = page.find("wire:snapshot=\"").expect("the page should hold a snapshot") + "wire:snapshot=\"".len();
    let end = start + page[start..].find('"').unwrap();

    page[start..end].replace("&quot;", "\"").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn call(snapshot: &str, method: &str, params: Value) -> Value {
    json!({ "components": [{ "snapshot": snapshot, "updates": {}, "calls": [{ "method": method, "params": params }] }] })
}

#[laravel::test(app = create)]
async fn a_property_holds_an_upload_until_a_method_stores_it(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;

    let profile = livewire::testing::test(Profile::default())
        .await?
        .upload("photo", "holiday photo.png", b"png bytes".to_vec())
        .await?
        .assert_dispatched("upload:finished")
        .assert_see("Photo: holiday photo.png");

    // The browser only ever sees a signed reference to the file.
    let reference = profile.get("photo").unwrap();
    assert!(reference.as_str().unwrap().starts_with("livewire-file:"));
    let photo = profile.instance().photo.expect("the property holds the upload");
    assert_eq!(photo.client_name(), "holiday photo.png");
    assert_eq!(photo.extension().as_deref(), Some("png"));
    assert!(photo.is_previewable());
    disk.assert_exists(&photo.path()).await;

    let profile = profile.call("save", []).await?.assert_set("stored_at", "avatars/me.png");
    disk.assert_exists("avatars/me.png").await;

    // Several files collect in a list, and one can be taken out again.
    let profile = profile
        .upload_multiple("documents", vec![("a.pdf".to_owned(), b"a".to_vec()), ("b.pdf".to_owned(), b"b".to_vec())])
        .await?
        .assert_count("documents", 2)
        .upload("documents", "c.pdf", b"c".to_vec())
        .await?
        .assert_count("documents", 3);
    let first = profile.instance().documents[0].clone();
    let profile = profile
        .call("_removeUpload", [json!("documents"), json!(first.filename())])
        .await?
        .assert_dispatched("upload:removed")
        .assert_count("documents", 2);
    disk.assert_missing(&first.path()).await;
    drop(profile);

    Ok(())
}

#[laravel::test(app = create)]
async fn the_browser_cannot_name_a_file_the_server_did_not_store(_app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let profile = livewire::testing::test(Profile::default()).await?;

    // Neither as a finished upload nor by setting the property.
    let forged = json!(["0000000000000000000000000000000000000000000000000000000000000000:../../.env"]);
    assert!(profile.call("_finishUpload", [json!("photo"), forged, json!(false)]).await.is_err());

    let profile = livewire::testing::test(Profile::default()).await?;
    assert!(profile.set("photo", "livewire-file:nope:secrets.txt").await.is_err());

    Ok(())
}

#[laravel::test(app = create)]
async fn the_browsers_three_steps_work_over_http(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let page = app.get("/profile").await;
    let snapshot = snapshot_in(&page.text());
    let update = |body: Value| app.post(livewire::UPDATE_URI).header("X-Livewire", "true").with_cookies_from(&page).json(body);

    // 1. Ask where to upload. The answer is an event with a signed URL, and no re-render.
    let started = update(call(&snapshot, "_startUpload", json!(["photo", [{ "name": "me.png", "size": 9, "type": "image/png" }], false]))).await;
    started.assert_ok();
    let effects = &started.json()["components"][0]["effects"];
    assert!(effects.get("html").is_none());
    assert_eq!(effects["dispatches"][0]["name"], "upload:generatedSignedUrl");
    assert_eq!(effects["dispatches"][0]["self"], true);
    let url = effects["dispatches"][0]["params"]["url"].as_str().unwrap().to_owned();

    // 2. Post the file there. Without the signature the endpoint refuses.
    app.post("/livewire/upload-file").with_cookies_from(&page).attach("files[]", Attachment::fake("me.png", 9)).await.assert_status(401);
    let uploaded = app.post(&url).with_cookies_from(&page).attach("files[]", Attachment::fake("me.png", 9)).await;
    uploaded.assert_ok();
    let paths = uploaded.json()["paths"].clone();
    assert_eq!(paths.as_array().unwrap().len(), 1);

    // 3. Tell the component. Its property now refers to the stored file.
    let snapshot = started.json()["components"][0]["snapshot"].as_str().unwrap().to_owned();
    let finished = update(call(&snapshot, "_finishUpload", json!(["photo", paths, false]))).await;
    finished.assert_ok();
    let body = finished.json();
    assert!(body["components"][0]["effects"]["html"].as_str().unwrap().contains("Photo: me.png"));
    let filename = body["components"][0]["effects"]["dispatches"][0]["params"]["tmpFilenames"][0].as_str().unwrap().to_owned();
    disk.assert_exists(&format!("livewire-tmp/{filename}")).await;

    Ok(())
}

/// A 1×1 PNG.
const PIXEL: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f,
    0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0d, 0x0a, 0x2d, 0xb4, 0, 0, 0,
    0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[laravel::test(app = create)]
async fn uploads_are_validated_by_what_they_contain(_app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let test = async |name: &str, contents: Vec<u8>| {
        livewire::testing::test(Profile::default()).await?.upload("photo", name, contents).await?.call("check", []).await
    };

    test("pixel.png", PIXEL.to_vec()).await?.assert_has_no_errors();
    // The name says PNG; the contents do not.
    test("fake.png", b"just text".to_vec()).await?.assert_has_error("photo", "image").assert_has_error("photo", "mimes");
    // Over one kilobyte.
    let mut large = PIXEL.to_vec();
    large.resize(3000, 0);
    test("large.png", large).await?.assert_has_error("photo", "max").assert_has_no_error_rule("photo", "image");
    livewire::testing::test(Profile::default()).await?.call("check", []).await?.assert_has_error("photo", "required");

    let photo = livewire::testing::test(Profile::default()).await?.upload("photo", "pixel.png", PIXEL.to_vec()).await?.instance().photo.unwrap();
    assert_eq!(photo.facts().dimensions, Some((1, 1)));
    assert_eq!(photo.facts().kind.as_deref(), Some("png"));

    // A file over the endpoint's limit never reaches the property.
    let huge = vec![0; 13 * 1024 * 1024];
    let profile = livewire::testing::test(Profile::default()).await?.upload("photo", "huge.bin", huge).await?;
    profile.assert_has_error("photo", "max").assert_set("photo", Value::Null).assert_dispatched("upload:errored");

    Ok(())
}

#[laravel::test(app = create)]
async fn uploads_older_than_a_day_are_removed_by_the_next_upload(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let old = livewire::testing::test(Profile::default()).await?.upload("photo", "old.png", PIXEL.to_vec()).await?.instance().photo.unwrap();
    disk.assert_exists(&old.path()).await;

    app.travel(25.hours());
    let new = livewire::testing::test(Profile::default()).await?.upload("photo", "new.png", PIXEL.to_vec()).await?.instance().photo.unwrap();
    disk.assert_missing(&old.path()).await;
    disk.assert_exists(&new.path()).await;

    Ok(())
}
