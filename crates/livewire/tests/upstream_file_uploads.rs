//! Translated from upstream `src/Features/SupportFileUploads/UnitTest.php`.
//!
//! What differs throughout, and is named in each adapted row's reason:
//!
//! - `temporary_url()` works only where a component is handled, so tests call it inside
//!   `component.inspect(..)` instead of on the instance.
//! - There is no meta file next to a temporary file: the client's name, the size and the kind
//!   of the contents are part of the signed file name.
//! - The upload route's middleware is chosen on the provider, and there is no list of
//!   middleware names to inspect: tests watch which middleware run, and in which order.
//!
//! Tests at the end of the file that carry no claim probe what upstream has no test for.

mod common;

use std::collections::BTreeMap;

use std::sync::Mutex;

use hmac::{Hmac, Mac};
use laravel::Result;
use laravel::config::filesystems::{Filesystems, LocalDisk};
use laravel::http::client::Attachment;
use laravel::http::middleware::Throttle;
use laravel::http::{Next, Request, Response, middleware};
use laravel::stream::TryStreamExt;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::testing::Testable;
use livewire::{LivewireConfig, LivewireServiceProvider, Rules, TemporaryUpload};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha256;

use crate::common::create;

/// An application with the `avatars` disk upstream's tests store on, and `tmp-for-tests`, the
/// disk upstream's test suite keeps temporary uploads on.
fn configure(change: fn(&mut LivewireConfig)) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new());
        })
        .with_config(move |config, _| {
            let filesystems = config.section_mut::<Filesystems>();
            filesystems.add_disk("avatars", LocalDisk::new("storage/app/avatars"));
            filesystems.add_disk("tmp-for-tests", LocalDisk::new("storage/app/tmp-for-tests"));
            change(config.section_mut::<LivewireConfig>());
        })
        .create()
}

fn with_avatars() -> Application {
    configure(|_| {})
}

/// PHP: `config()->set('livewire.temporary_file_upload.rules', 'file|max:50')`.
fn with_a_limit_of_50_kilobytes() -> Application {
    configure(|config| config.upload_max_kilobytes = Some(50))
}

/// PHP: `config()->set('livewire.temporary_file_upload.disk', 's3')`.
fn with_uploads_on_s3() -> Application {
    configure(|config| config.upload_disk = Some("s3".to_owned()))
}

/// PHP: upstream's test suite, where temporary uploads wait on `tmp-for-tests`.
fn with_uploads_on_their_own_disk() -> Application {
    configure(|config| config.upload_disk = Some("tmp-for-tests".to_owned()))
}

/// PHP: `config()->set('livewire.temporary_file_upload.cleanup', false)`.
fn without_cleanup() -> Application {
    configure(|config| config.upload_cleanup = false)
}

/// PHP: `config()->set('livewire.temporary_file_upload.preview_mimes', ['pdf'])`.
fn with_previews_of_pdf() -> Application {
    configure(|config| config.upload_preview_extensions = vec!["pdf".to_owned()])
}

/// Which middleware ran for the requests a test marked with an `x-test` header, in order.
static RAN: Mutex<Vec<(String, &'static str)>> = Mutex::new(Vec::new());

fn note(request: &Request, middleware: &'static str) {
    if let Some(test) = request.header("x-test") {
        RAN.lock().unwrap().push((test.to_owned(), middleware));
    }
}

fn ran(test: &str) -> Vec<&'static str> {
    RAN.lock().unwrap().iter().filter(|(marked, _)| marked == test).map(|(_, middleware)| *middleware).collect()
}

/// PHP: `DummyMiddleware`, which throws the route's list of middleware. This one notes that it
/// ran.
#[middleware]
async fn dummy(request: Request, next: Next) -> Response {
    note(&request, "dummy");
    next.run(request).await
}

/// Stands for `throttle:60,1` where a test needs to see that it ran.
#[middleware]
async fn throttle(request: Request, next: Next) -> Response {
    note(&request, "throttle");
    next.run(request).await
}

/// A middleware of the `web` group.
#[middleware]
async fn web(request: Request, next: Next) -> Response {
    note(&request, "web");
    next.run(request).await
}

/// An application whose upload route has the middleware `upload_route` gives it, and whose
/// `web` group notes that it ran.
fn with_upload_route(upload_route: fn(&mut laravel::routing::Route)) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(move |providers| {
            providers.add(LivewireServiceProvider::new().upload_route(upload_route));
        })
        .with_middleware(|middleware, _| {
            middleware.web(|group| {
                group.append(web);
            });
        })
        .create()
}

/// PHP: `config()->set('livewire.temporary_file_upload.middleware', DummyMiddleware::class)`.
fn with_dummy_middleware() -> Application {
    with_upload_route(|route| {
        route.middleware(dummy);
    })
}

/// PHP: `config()->set('livewire.temporary_file_upload.middleware', ['throttle:60,1', DummyMiddleware::class])`.
fn with_throttle_and_dummy_middleware() -> Application {
    with_upload_route(|route| {
        route.middleware(Throttle::per_minute(60));
        route.middleware(throttle);
        route.middleware(dummy);
    })
}

/// PHP: `config()->set('livewire.temporary_file_upload.middleware', ['throttle:60,1'])`.
fn with_throttle_middleware() -> Application {
    with_upload_route(|route| {
        route.middleware(throttle);
    })
}

/// PHP: `config()->set('filesystems.default', 's3')`.
fn with_s3_as_default_disk() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new());
        })
        .with_config(|config, _| {
            let filesystems = config.section_mut::<Filesystems>();
            filesystems.add_disk("avatars", LocalDisk::new("storage/app/avatars"));
            filesystems.default = "s3".to_owned();
        })
        .create()
}

/// A PNG of the given size in pixels, padded to at least `kilobytes`.
/// PHP: `UploadedFile::fake()->image('a.png', $width, $height)->size($kilobytes)`.
fn png(width: u32, height: u32, kilobytes: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes.resize(bytes.len().max(kilobytes * 1024), 0);
    bytes
}

/// PHP: `UploadedFile::fake()->image('avatar.jpg')`, which is 10 by 10 pixels.
fn image() -> Vec<u8> {
    png(10, 10, 0)
}

/// A file of zero bytes. PHP: `UploadedFile::fake()->create('avatar.xls', $kilobytes)`.
fn blank(kilobytes: usize) -> Vec<u8> {
    vec![0; kilobytes * 1024]
}

fn named(name: &str, contents: Vec<u8>) -> (String, Vec<u8>) {
    (name.to_owned(), contents)
}

/// PHP: `$photo->temporaryUrl()`.
async fn temporary_url(component: &Testable<FileUploadComponent>) -> Result<String> {
    component.inspect(|component| component.photo.expect("the property should hold an upload").temporary_url()).await?
}

/// The temporary files on a disk. PHP: `FileUploadConfiguration::storage()->allFiles()`.
async fn temporary_files(disk: &storage::Disk) -> Result<Vec<String>> {
    disk.all_files("").try_collect().await
}

/// The reference a server with this application's key would issue for `filename`.
fn reference_to(filename: &str) -> String {
    let key = laravel::config().app.key.clone().unwrap_or_default();
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).unwrap();
    mac.update(format!("upload:{filename}").as_bytes());

    format!("livewire-file:{}:{filename}", hex::encode(mac.finalize().into_bytes()))
}

/// A URL signed as this application signs upload and preview URLs.
fn signed(path: &str, expires: u64) -> String {
    let key = laravel::config().app.key.clone().unwrap_or_default();
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).unwrap();
    mac.update(format!("{path}|{expires}").as_bytes());

    format!("{path}?expires={expires}&signature={}", hex::encode(mac.finalize().into_bytes()))
}

/// The application's time, which signed URLs go by.
fn now() -> u64 {
    u64::try_from(laravel::now().timestamp().as_second()).unwrap()
}

/// PHP: `FileUploadComponent`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileUploadComponent {
    file: Option<TemporaryUpload>,
    photo: Option<TemporaryUpload>,
    photos: Vec<TemporaryUpload>,
    photos_array: Vec<TemporaryUpload>,
    stored_filename: Option<String>,
}

#[livewire::component]
impl FileUploadComponent {
    fn updated_photo(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("photo", "image|max:300")).map(|_| ())
    }

    fn updated_photos(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("photos.*", "image|max:300")).map(|_| ())
    }

    pub async fn upload(&mut self, name: String) -> Result<()> {
        let photo = self.photo.as_ref().ok_or_else(|| laravel::abort(500))?;
        photo.store_as_on("avatars", "/", &name).await.map(|_| ())
    }

    pub async fn upload_multiple(&mut self, base_name: String) -> Result<()> {
        for (number, photo) in self.photos.iter().enumerate() {
            photo.store_as_on("avatars", "/", &format!("{base_name}{}.png", number + 1)).await?;
        }
        Ok(())
    }

    pub async fn upload_photos_array(&mut self, base_name: String) -> Result<()> {
        for (number, photo) in self.photos_array.iter().enumerate() {
            photo.store_as_on("avatars", "/", &format!("{base_name}{}.png", number + 1)).await?;
        }
        Ok(())
    }

    pub async fn upload_and_set_stored_filename(&mut self) -> Result<()> {
        let photo = self.photo.as_ref().ok_or_else(|| laravel::abort(500))?;
        self.stored_filename = Some(photo.store_on("avatars", "/").await?);
        Ok(())
    }

    pub fn validate_upload(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("photo", "file|max:100")).map(|_| ())
    }

    pub fn validate_multiple_uploads(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("photos.*", "file|max:100")).map(|_| ())
    }

    /// PHP: `Rule::dimensions()->maxWidth(100)->maxHeight(100)`.
    pub fn validate_upload_with_dimensions(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("photo", "dimensions:max_width=100,max_height=100")).map(|_| ())
    }

    pub fn remove_photo(&mut self, key: usize) {
        self.photos.remove(key);
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `$obj` of `FileUploadInArrayComponent`, an array with fixed keys.
#[derive(Serialize, Deserialize)]
struct Obj<Files> {
    first_name: Option<String>,
    last_name: Option<String>,
    first_number: i64,
    second_number: i64,
    file_uploads: Files,
}

impl<Files: Default> Default for Obj<Files> {
    fn default() -> Self {
        Self { first_name: None, last_name: None, first_number: 2, second_number: 99, file_uploads: Files::default() }
    }
}

/// PHP: `FileUploadInArrayComponent`, where `obj.file_uploads` takes several files.
#[derive(Default, Serialize, Deserialize)]
struct FileUploadInArrayComponent {
    obj: Obj<Vec<TemporaryUpload>>,
}

#[livewire::component]
impl FileUploadInArrayComponent {
    pub fn remove_photo(&mut self, key: usize) {
        self.obj.file_uploads.remove(key);
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `FileUploadInArrayComponent`, where `obj.file_uploads` takes one file. The PHP
/// property is untyped and holds either; a Rust field is one or the other.
#[derive(Default, Serialize, Deserialize)]
struct SingleFileUploadInArrayComponent {
    obj: Obj<Option<TemporaryUpload>>,
}

#[livewire::component]
impl SingleFileUploadInArrayComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `FileReadContentComponent`.
#[derive(Default, Serialize, Deserialize)]
struct FileReadContentComponent {
    file: Option<TemporaryUpload>,
    content: String,
}

#[livewire::component]
impl FileReadContentComponent {
    async fn updated_file(&mut self) -> Result<()> {
        if let Some(file) = &self.file {
            self.content = String::from_utf8_lossy(&file.bytes().await?).into_owned();
        }
        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `FileExtensionValidatorComponent`. It extends `FileUploadComponent`, so it has that
/// one's `updatedPhoto` too.
#[derive(Default, Serialize, Deserialize)]
struct FileExtensionValidatorComponent {
    photo: Option<TemporaryUpload>,
}

#[livewire::component]
impl FileExtensionValidatorComponent {
    fn updated_photo(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("photo", "image|max:300")).map(|_| ())
    }

    pub async fn save(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("photo", "extensions:png"))?;
        let photo = self.photo.as_ref().ok_or_else(|| laravel::abort(500))?;
        let name = format!("malicious.{}", photo.extension().unwrap_or_default());
        photo.store_as_on("avatars", "/", &name).await.map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// A component that checks its upload against one rule. PHP: the validators the three
/// `test_temporary_upload_*` tests build by hand.
#[derive(Default, Serialize, Deserialize)]
struct MimesComponent {
    file: Option<TemporaryUpload>,
}

#[livewire::component]
impl MimesComponent {
    pub fn check(&mut self, rules: String) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("file", rules.as_str())).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: one row of `NestedFileUploadComponent::$data`.
#[derive(Default, Serialize, Deserialize)]
struct Row {
    image: Option<TemporaryUpload>,
    caption: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Section {
    rows: BTreeMap<String, Row>,
}

#[derive(Serialize, Deserialize)]
struct Data {
    sections: BTreeMap<String, Section>,
}

/// PHP: `NestedFileUploadComponent`.
#[derive(Serialize, Deserialize)]
struct NestedFileUploadComponent {
    data: Data,
}

impl Default for NestedFileUploadComponent {
    fn default() -> Self {
        let rows = BTreeMap::from([("one".to_owned(), Row::default()), ("two".to_owned(), Row::default())]);

        Self { data: Data { sections: BTreeMap::from([("first".to_owned(), Section { rows })]) } }
    }
}

#[livewire::component]
impl NestedFileUploadComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `UseProvidedMimeTypeDuringTestingComponent`. It extends `FileUploadComponent`, so it
/// has that one's `updatedPhoto` too.
#[derive(Default, Serialize, Deserialize)]
struct UseProvidedMimeTypeDuringTestingComponent {
    photo: Option<TemporaryUpload>,
}

#[livewire::component]
impl UseProvidedMimeTypeDuringTestingComponent {
    fn updated_photo(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("photo", "image|max:300")).map(|_| ())
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("photo", "mimetypes:image/png")).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `FileUploadToDefaultDiskComponent`.
#[derive(Default, Serialize, Deserialize)]
struct FileUploadToDefaultDiskComponent {
    photo: Option<TemporaryUpload>,
}

#[livewire::component]
impl FileUploadToDefaultDiskComponent {
    pub async fn save(&mut self) -> Result<()> {
        self.photo.as_ref().ok_or_else(|| laravel::abort(500))?.store_as("images", "avatar.jpg").await.map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_can_set_a_file_as_a_property_and_store_it
#[laravel::test(app = with_avatars)]
async fn can_set_a_file_as_a_property_and_store_it(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("upload", [json!("uploaded-avatar.png")])
        .await?;

    avatars.assert_exists("uploaded-avatar.png").await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_can_remove_a_file_property
#[laravel::test(app = create)]
async fn can_remove_a_file_property(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?;

    let tmp_filename = component.instance().photo.unwrap().filename().to_owned();

    component
        .call("_removeUpload", [json!("photo"), json!(tmp_filename)])
        .await?
        .assert_dispatched_with("upload:removed", json!({ "name": "photo", "tmpFilename": tmp_filename }))
        .assert_set("photo", Value::Null);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_cant_remove_a_file_property_with_mismatched_filename_provided
#[laravel::test(app = create)]
async fn cant_remove_a_file_property_with_mismatched_filename_provided(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?;

    component
        .call("_removeUpload", [json!("photo"), json!("mismatched-filename.png")])
        .await?
        .assert_not_dispatched_with("upload:removed", json!({ "name": "photo", "tmpFilename": "mismatched-filename.png" }))
        .assert_not_set("photo", Value::Null);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_can_remove_a_file_from_an_array_of_files_property
#[laravel::test(app = create)]
async fn can_remove_a_file_from_an_array_of_files_property(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let component = livewire(FileUploadComponent::default())
        .await?
        .upload_multiple("photos", vec![named("avatar1.jpg", image()), named("avatar2.jpg", image())])
        .await?;

    let tmp_files = component.instance().photos;

    let component = component
        .call("_removeUpload", [json!("photos"), json!(tmp_files[1].filename())])
        .await?
        .assert_dispatched_with("upload:removed", json!({ "name": "photos", "tmpFilename": tmp_files[1].filename() }));

    let tmp_files = component.refresh().await?.instance().photos;

    assert_eq!(tmp_files.len(), 1);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_if_the_file_property_is_an_array_the_uploaded_file_will_append_to_the_array
#[laravel::test(app = with_avatars)]
async fn if_the_file_property_is_an_array_the_uploaded_file_will_append_to_the_array(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photosArray", "avatar1.jpg", image())
        .await?
        .upload("photosArray", "avatar2.jpg", image())
        .await?
        .call("uploadPhotosArray", [json!("uploaded-avatar")])
        .await?;

    avatars.assert_exists("uploaded-avatar1.png").await;
    avatars.assert_exists("uploaded-avatar2.png").await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_storing_a_file_returns_its_filename
#[laravel::test(app = with_avatars)]
async fn storing_a_file_returns_its_filename(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    let stored_filename = livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("uploadAndSetStoredFilename", [])
        .await?
        .get("storedFilename")
        .unwrap();

    avatars.assert_exists(stored_filename.as_str().unwrap()).await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_storing_a_file_uses_uploaded_file_hashname
#[laravel::test(app = with_avatars)]
async fn storing_a_file_uses_uploaded_file_hashname(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    let component = livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("uploadAndSetStoredFilename", [])
        .await?;

    // PHP asks the file it uploaded; here the name belongs to the temporary upload.
    avatars.assert_exists(&component.instance().photo.unwrap().hash_name()).await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_s3_driver_only_supports_single_file_uploads
#[laravel::test(app = with_uploads_on_s3)]
async fn s3_driver_only_supports_single_file_uploads(_app: Application) -> Result<()> {
    storage::fake("s3")?;

    // PHP's `set` with a file asks for an upload URL first; that is where this fails.
    let files = json!([{ "name": "avatar.jpg", "size": 29, "type": "image/jpeg" }]);
    let error = livewire(FileUploadComponent::default())
        .await?
        .call("_startUpload", [json!("photos"), files, json!(true)])
        .await
        .err()
        .expect("an S3 disk takes one file per upload");
    assert!(error.is::<livewire::S3DoesntSupportMultipleFileUploads>(), "{error}");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_can_set_a_file_as_a_property_using_the_s3_driver_and_store_it
#[laravel::test(app = with_uploads_on_s3)]
async fn can_set_a_file_as_a_property_using_the_s3_driver_and_store_it(_app: Application) -> Result<()> {
    let s3 = storage::fake("s3")?;
    let avatars = storage::fake("avatars")?;

    let component =
        livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?.call("upload", [json!("uploaded-avatar.png")]).await?;

    s3.assert_exists(&component.instance().photo.unwrap().path()).await;
    avatars.assert_exists("uploaded-avatar.png").await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_can_get_a_file_original_name
#[laravel::test(app = create)]
async fn can_get_a_file_original_name(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?;

    let tmp_file = component.instance().photo.unwrap();

    assert_eq!(tmp_file.client_name(), "avatar.jpg");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_can_get_multiple_files_original_name
#[laravel::test(app = create)]
async fn can_get_multiple_files_original_name(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let component = livewire(FileUploadComponent::default())
        .await?
        .upload_multiple("photos", vec![named("avatar1.jpg", image()), named("avatar2.jpg", image())])
        .await?;

    let tmp_files = component.instance().photos;

    assert_eq!(tmp_files[0].client_name(), "avatar1.jpg");
    assert_eq!(tmp_files[1].client_name(), "avatar2.jpg");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_can_set_multiple_files_as_a_property_and_store_them
#[laravel::test(app = with_avatars)]
async fn can_set_multiple_files_as_a_property_and_store_them(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload_multiple("photos", vec![named("avatar1.jpg", image()), named("avatar2.jpg", image())])
        .await?
        .call("uploadMultiple", [json!("uploaded-avatar")])
        .await?;

    avatars.assert_exists("uploaded-avatar1.png").await;
    avatars.assert_exists("uploaded-avatar2.png").await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_a_file_cant_be_larger_than_12mb_or_the_global_livewire_uploader_will_fail
#[laravel::test(app = create)]
async fn a_file_cant_be_larger_than_12mb_or_the_global_livewire_uploader_will_fail(_app: Application) -> Result<()> {
    storage::fake("local")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", png(10, 10, 13000))
        .await?
        .assert_has_errors(&["photo"]);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_the_global_upload_validation_rules_can_be_configured_and_the_error_messages_show_as_normal_validation_errors_for_the_property
#[laravel::test(app = with_a_limit_of_50_kilobytes)]
async fn the_global_upload_validation_rules_can_be_configured_and_the_error_messages_show_as_normal_validation_errors_for_the_property(
    _app: Application,
) -> Result<()> {
    storage::fake("local")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", png(10, 10, 100))
        .await?
        .assert_has_errors(&["photo"]);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_multiple_files_cant_be_larger_than_12mb_or_the_global_livewire_uploader_will_fail
#[laravel::test(app = create)]
async fn multiple_files_cant_be_larger_than_12mb_or_the_global_livewire_uploader_will_fail(_app: Application) -> Result<()> {
    storage::fake("local")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload_multiple("photos", vec![named("avatar.jpg", png(10, 10, 13000)), named("avatar.jpg", png(10, 10, 13000))])
        .await?
        .assert_has_errors(&["photos.0"])
        .assert_has_errors(&["photos.1"]);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_an_uploaded_file_can_be_validated
#[laravel::test(app = create)]
async fn an_uploaded_file_can_be_validated(_app: Application) -> Result<()> {
    storage::fake("local")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", png(10, 10, 200))
        .await?
        .call("validateUpload", [])
        .await?
        .assert_has_error("photo", "max");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_an_uploaded_file_can_be_validated_when_default_disk_uses_s3_driver
#[laravel::test(app = with_s3_as_default_disk)]
async fn an_uploaded_file_can_be_validated_when_default_disk_uses_s3_driver(_app: Application) -> Result<()> {
    storage::fake("s3")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", png(10, 10, 200))
        .await?
        .call("validateUpload", [])
        .await?
        .assert_has_error("photo", "max");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_multiple_uploaded_files_can_be_validated
#[laravel::test(app = create)]
async fn multiple_uploaded_files_can_be_validated(_app: Application) -> Result<()> {
    storage::fake("local")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload_multiple("photos", vec![named("avatar.jpg", image()), named("avatar.jpg", png(10, 10, 200))])
        .await?
        .call("validateMultipleUploads", [])
        .await?
        .assert_has_error("photos.1", "max");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_a_file_can_be_validated_in_real_time
#[laravel::test(app = create)]
async fn a_file_can_be_validated_in_real_time(_app: Application) -> Result<()> {
    storage::fake("local")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.xls", blank(75))
        .await?
        .assert_has_error("photo", "image");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_multiple_files_can_be_validated_in_real_time
#[laravel::test(app = create)]
async fn multiple_files_can_be_validated_in_real_time(_app: Application) -> Result<()> {
    storage::fake("local")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload_multiple("photos", vec![named("avatar.png", image()), named("avatar.xls", blank(75))])
        .await?
        .assert_has_error("photos.1", "image");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_file_upload_global_validation_can_be_translated
#[laravel::test(app = create)]
async fn file_upload_global_validation_can_be_translated(_app: Application) -> Result<()> {
    storage::fake("local")?;

    let test = livewire(FileUploadComponent::default())
        .await?
        .upload("file", "upload.xls", blank(100))
        .await?
        .call("_uploadErrored", [json!("file"), Value::Null, json!(false)])
        .await?
        .assert_has_errors(&["file"]);

    // There is no translator to rename the attribute to "upload".
    assert_eq!(test.errors()["file"][0], "The file failed to upload.");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_file_upload_error_with_malformed_json_falls_back_to_default_message
#[laravel::test(app = create)]
async fn file_upload_error_with_malformed_json_falls_back_to_default_message(_app: Application) -> Result<()> {
    storage::fake("local")?;

    // JSON without an `errors` key.
    let malformed = r#"{"message":"Something went wrong"}"#;
    let test = livewire(FileUploadComponent::default())
        .await?
        .upload("file", "upload.xls", blank(100))
        .await?
        .call("_uploadErrored", [json!("file"), json!(malformed), json!(false)])
        .await?
        .assert_has_errors(&["file"]);

    assert_eq!(test.errors()["file"][0], "The file failed to upload.");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_image_dimensions_can_be_validated
#[laravel::test(app = with_avatars)]
async fn image_dimensions_can_be_validated(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.png", png(100, 200, 0))
        .await?
        .call("validateUploadWithDimensions", [])
        .await?
        .assert_has_error("photo", "dimensions");

    avatars.assert_missing("uploaded-avatar.png").await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_invalid_file_extension_can_validate_dimensions
#[laravel::test(app = with_avatars)]
async fn invalid_file_extension_can_validate_dimensions(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "not-a-png-image.pdf", blank(512))
        .await?
        .call("validateUploadWithDimensions", [])
        .await?
        .assert_has_error("photo", "dimensions");

    avatars.assert_missing("uploaded-not-a-png-image.png").await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_can_preview_a_temporary_file_with_a_temporary_signed_url
#[laravel::test(app = create)]
async fn can_preview_a_temporary_file_with_a_temporary_signed_url(app: Application) -> Result<()> {
    storage::fake("local")?;
    let file = image();

    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", file.clone()).await?;
    let photo = component.instance().photo.unwrap();

    let response = app.get(&temporary_url(&component).await?).await;
    response.assert_ok();
    assert_eq!(response.text(), String::from_utf8_lossy(&file));
    response.assert_header("content-length", &file.len().to_string());

    assert!(photo.is_previewable());

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_file_is_not_sent_on_cache_hit
#[laravel::test(app = create)]
async fn file_is_not_sent_on_cache_hit(app: Application) -> Result<()> {
    storage::fake("local")?;
    let file = image();

    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", file.clone()).await?;
    let url = temporary_url(&component).await?;

    let response = app.get(&url).await;
    assert_eq!(response.text(), String::from_utf8_lossy(&file));

    let last_modified = response.header("last-modified").expect("the preview should say when the file changed").to_owned();
    let cached = app.get(&url).header("If-Modified-Since", &last_modified).await;
    cached.assert_status(304);
    assert_eq!(cached.text(), "");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_cant_preview_a_non_image_temporary_file_with_a_temporary_signed_url
#[laravel::test(app = create)]
async fn cant_preview_a_non_image_temporary_file_with_a_temporary_signed_url(_app: Application) -> Result<()> {
    storage::fake("local")?;

    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.pdf", blank(0)).await?;
    let photo = component.instance().photo.unwrap();

    let error = temporary_url(&component).await.expect_err("a PDF has no preview URL");
    assert!(error.is::<livewire::FileNotPreviewable>(), "{error}");

    assert!(!photo.is_previewable());

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_allows_setting_file_types_for_temporary_signed_urls_in_config
#[laravel::test(app = with_previews_of_pdf)]
async fn allows_setting_file_types_for_temporary_signed_urls_in_config(app: Application) -> Result<()> {
    storage::fake("local")?;
    let file = b"%PDF-1.4 file".to_vec();

    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "file.pdf", file.clone()).await?;

    let response = app.get(&temporary_url(&component).await?).await;
    response.assert_ok();
    assert_eq!(response.text().into_bytes(), file);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_public_temporary_file_url_must_have_valid_signature
#[laravel::test(app = create)]
async fn public_temporary_file_url_must_have_valid_signature(app: Application) -> Result<()> {
    storage::fake("local")?;
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?;
    let url = temporary_url(&component).await?;

    let without_signature = url.split("&signature=").next().unwrap();
    assert_ne!(without_signature, url);
    app.get(without_signature).await.assert_status(401);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_file_paths_cant_include_slashes_which_would_allow_them_to_access_other_private_directories
#[laravel::test(app = create)]
async fn file_paths_cant_include_slashes_which_would_allow_them_to_access_other_private_directories(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?;

    // Try to hijack the photo property to a path outside the temporary directory, with a
    // signature the server would accept for a harmless name.
    assert!(component.set("photo", reference_to("../dangerous.png")).await.is_err());

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_can_preview_a_temporary_files_with_a_temporary_signed_url_from_s3
#[laravel::test(app = with_uploads_on_s3)]
async fn can_preview_a_temporary_files_with_a_temporary_signed_url_from_s3(app: Application) -> Result<()> {
    storage::fake("s3")?;
    let file = image();

    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", file.clone()).await?;

    // As upstream does when testing, the preview is served by the application, not by S3.
    let response = app.get(&temporary_url(&component).await?).await;
    response.assert_ok();
    assert_eq!(response.text(), String::from_utf8_lossy(&file));

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_removing_first_item_from_array_of_temporary_uploaded_files_serializes_correctly
#[laravel::test(app = create)]
async fn removing_first_item_from_array_of_temporary_uploaded_files_serializes_correctly(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let files = (1..=4).map(|number| named(&format!("avatar{number}.jpg"), image())).collect();

    let component = livewire(FileUploadComponent::default()).await?.upload_multiple("photos", files).await?;

    assert_eq!(component.snapshot().state()["photos"].as_array().unwrap().len(), 4);

    let component = component.call("removePhoto", [json!(3)]).await?;
    assert_eq!(component.snapshot().state()["photos"].as_array().unwrap().len(), 3);

    let component = component.call("removePhoto", [json!(0)]).await?;
    assert_eq!(component.snapshot().state()["photos"].as_array().unwrap().len(), 2);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_removing_first_item_from_array_of_temporary_uploaded_files_serializes_correctly_with_in_array_public_property
#[laravel::test(app = create)]
async fn removing_first_item_from_array_of_temporary_uploaded_files_serializes_correctly_with_in_array_public_property(
    _app: Application,
) -> Result<()> {
    storage::fake("local")?;
    let files = (1..=4).map(|number| named(&format!("avatar{number}.jpg"), image())).collect();

    let component = livewire(FileUploadInArrayComponent::default())
        .await?
        .upload_multiple("obj.file_uploads", files)
        .await?
        .set("obj.first_name", "john")
        .await?
        .set("obj.last_name", "doe")
        .await?;

    assert_eq!(component.get("obj.first_name"), Some(json!("john")));

    assert_eq!(component.get("obj.last_name"), Some(json!("doe")));

    assert_eq!(component.snapshot().state()["obj"]["file_uploads"].as_array().unwrap().len(), 4);

    let component = component.call("removePhoto", [json!(3)]).await?;
    assert_eq!(component.snapshot().state()["obj"]["file_uploads"].as_array().unwrap().len(), 3);

    let component = component.call("removePhoto", [json!(0)]).await?;
    assert_eq!(component.snapshot().state()["obj"]["file_uploads"].as_array().unwrap().len(), 2);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_it_can_upload_multiple_file_within_array_public_property
#[laravel::test(app = create)]
async fn it_can_upload_multiple_file_within_array_public_property(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let files = (1..=4).map(|number| named(&format!("avatar{number}.jpg"), image())).collect();

    let component = livewire(FileUploadInArrayComponent::default())
        .await?
        .upload_multiple("obj.file_uploads", files)
        .await?
        .set("obj.first_name", "john")
        .await?
        .set("obj.last_name", "doe")
        .await?;

    let tmp_files = component.instance().obj.file_uploads;

    assert_eq!(component.get("obj.first_name"), Some(json!("john")));

    assert_eq!(component.get("obj.last_name"), Some(json!("doe")));

    let component = component.set("obj.first_number", 10).await?;

    assert_eq!(component.get("obj.first_number"), Some(json!(10)));

    assert_eq!(component.get("obj.second_number"), Some(json!(99)));

    for index in 0..4 {
        let reference = component.snapshot().state()["obj"]["file_uploads"][index].as_str().unwrap().to_owned();
        assert!(reference.starts_with("livewire-file:"));
    }

    assert_eq!(tmp_files.len(), 4);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_it_can_upload_single_file_within_array_public_property
#[laravel::test(app = create)]
async fn it_can_upload_single_file_within_array_public_property(_app: Application) -> Result<()> {
    storage::fake("local")?;

    let component = livewire(SingleFileUploadInArrayComponent::default())
        .await?
        .upload("obj.file_uploads", "avatar1.jpg", image())
        .await?
        .set("obj.first_name", "john")
        .await?
        .set("obj.last_name", "doe")
        .await?;

    assert_eq!(component.get("obj.first_name"), Some(json!("john")));

    assert_eq!(component.get("obj.last_name"), Some(json!("doe")));

    let component = component.set("obj.first_number", 10).await?;

    assert_eq!(component.get("obj.first_number"), Some(json!(10)));

    assert_eq!(component.get("obj.second_number"), Some(json!(99)));

    assert!(component.snapshot().state()["obj"]["file_uploads"].as_str().unwrap().starts_with("livewire-file:"));

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_it_returns_temporary_path_set_by_livewire
#[laravel::test(app = with_avatars)]
async fn it_returns_temporary_path_set_by_livewire(_app: Application) -> Result<()> {
    let disk = storage::fake("local")?;
    storage::fake("avatars")?;

    let photo = livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("upload", [json!("avatar.jpg")])
        .await?
        .instance()
        .photo
        .unwrap();

    // A path is relative to the disk here; its directory is the temporary one.
    assert_eq!(photo.path(), format!("{}/{}", livewire::uploads::DIRECTORY, photo.filename()));
    disk.assert_exists(&photo.path()).await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_file_content_can_be_retrieved_from_temporary_uploaded_files
#[laravel::test(app = create)]
async fn file_content_can_be_retrieved_from_temporary_uploaded_files(_app: Application) -> Result<()> {
    storage::fake("local")?;

    livewire(FileReadContentComponent::default())
        .await?
        .upload("file", "test.txt", "file content here")
        .await?
        .assert_set("content", "file content here");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_validation_of_file_uploads_while_time_traveling
#[laravel::test(app = with_avatars)]
async fn validation_of_file_uploads_while_time_traveling(app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    app.travel(1.month());

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("upload", [json!("uploaded-avatar.png")])
        .await?;

    avatars.assert_exists("uploaded-avatar.png").await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_extension_validation_cant_be_spoofed_by_manipulating_the_mime_type
#[laravel::test(app = with_avatars)]
async fn extension_validation_cant_be_spoofed_by_manipulating_the_mime_type(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    // PHP declares the empty file as `image/png`. A declared type is not kept here, so the
    // closest thing to a lie about the type is contents that are a PNG.
    livewire(FileExtensionValidatorComponent::default())
        .await?
        .upload("photo", "malicious.php", image())
        .await?
        .call("save", [])
        .await?
        .assert_has_errors(&["photo"]);

    avatars.assert_missing("malicious.php").await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_extension_validation_passes_for_a_file_with_an_allowed_extension
#[laravel::test(app = with_avatars)]
async fn extension_validation_passes_for_a_file_with_an_allowed_extension(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let avatars = storage::fake("avatars")?;

    livewire(FileExtensionValidatorComponent::default())
        .await?
        .upload("photo", "avatar.png", image())
        .await?
        .call("save", [])
        .await?
        .assert_has_no_error("photo");

    avatars.assert_exists("malicious.png").await;

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_temporary_upload_validation_uses_file_contents_instead_of_storage_metadata
#[laravel::test(app = create)]
async fn temporary_upload_validation_uses_file_contents_instead_of_storage_metadata(_app: Application) -> Result<()> {
    storage::fake("local")?;

    let component = livewire(MimesComponent::default()).await?.upload("file", "png-disguised-as.webp", image()).await?;
    let file = component.instance().file.unwrap();

    // The disk knows nothing of the file, which it holds as `.bin`; the upload knows what was
    // in it when it was stored.
    assert_eq!(storage::mime_type(&file.path()).await?.as_deref(), Some("application/octet-stream"));
    assert_eq!(file.facts().kind.as_deref(), Some("png"));

    let component = component.call("check", [json!("mimes:png|mimetypes:image/png")]).await?.assert_has_no_errors();
    component.call("check", [json!("mimes:webp|mimetypes:image/webp")]).await?.assert_has_error("file", "mimes").assert_has_error("file", "mimetypes");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_temporary_upload_mime_type_is_detected_past_an_id3_tag_larger_than_the_sample
#[laravel::test(app = create)]
async fn temporary_upload_mime_type_is_detected_past_an_id3_tag_larger_than_the_sample(_app: Application) -> Result<()> {
    storage::fake("local")?;

    // A 70 KiB ID3v2 tag (like one holding cover art) followed by MPEG audio frames.
    let mut song = b"ID3\x03\x00\x00\x00\x04\x30\x00".to_vec();
    song.extend(vec![0; 70 * 1024]);
    for _ in 0..10 {
        song.extend(b"\xFF\xFB\x90\x64");
        song.extend(vec![0; 413]);
    }

    let component = livewire(MimesComponent::default()).await?.upload("file", "song.mp3", song).await?;
    let file = component.instance().file.unwrap();

    assert_eq!(file.facts().kind.as_deref(), Some("mp3"));
    component.call("check", [json!("mimes:mp3")]).await?.assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_temporary_upload_mime_type_does_not_fall_back_to_storage_metadata_for_empty_files
#[laravel::test(app = create)]
async fn temporary_upload_mime_type_does_not_fall_back_to_storage_metadata_for_empty_files(_app: Application) -> Result<()> {
    storage::fake("local")?;

    let component = livewire(MimesComponent::default()).await?.upload("file", "empty.webp", blank(0)).await?;
    let file = component.instance().file.unwrap();

    assert_eq!(storage::mime_type(&file.path()).await?.as_deref(), Some("application/octet-stream"));
    // Unknown, which is what `application/octet-stream` says upstream.
    assert_eq!(file.facts().kind, None);
    component.call("check", [json!("mimes:webp")]).await?.assert_has_error("file", "mimes");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_a_meta_file_gets_stored_with_a_temporary_file
#[laravel::test(app = create)]
async fn a_meta_file_gets_stored_with_a_temporary_file(_app: Application) -> Result<()> {
    let disk = storage::fake("local")?;
    let file = image();

    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", file.clone()).await?;

    let temporary_file = component.instance().photo.unwrap();

    // What upstream keeps in `<filename>.json` is in the signed file name here.
    disk.assert_missing(&format!("livewire-tmp/{}.json", temporary_file.filename())).await;

    assert_eq!(temporary_file.client_name(), "avatar.jpg");
    assert_eq!(temporary_file.facts().kind.as_deref(), Some("png"));
    assert_eq!(temporary_file.facts().size, file.len() as u64);
    assert_eq!(temporary_file.facts().dimensions, Some((10, 10)));

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_file_name_falls_back_to_extracting_file_name_from_hash_if_no_meta_file_is_present
#[laravel::test(app = create)]
async fn file_name_falls_back_to_extracting_file_name_from_hash_if_no_meta_file_is_present(_app: Application) -> Result<()> {
    let disk = storage::fake("local")?;

    let temporary_file =
        livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?.instance().photo.unwrap();

    disk.assert_missing(&format!("livewire-tmp/{}.json", temporary_file.filename())).await;

    assert_eq!(temporary_file.client_name(), "avatar.jpg");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_nested_uploads_survive_an_update_to_one_of_their_ancestor_paths
#[laravel::test(app = create)]
async fn nested_uploads_survive_an_update_to_one_of_their_ancestor_paths(_app: Application) -> Result<()> {
    storage::fake("local")?;

    let component = livewire(NestedFileUploadComponent::default())
        .await?
        .upload("data.sections.first.rows.one.image", "one.jpg", image())
        .await?
        .upload("data.sections.first.rows.two.image", "two.jpg", image())
        .await?;

    let one = component.get("data.sections.first.rows.one.image").unwrap();
    let two = component.get("data.sections.first.rows.two.image").unwrap();

    assert!(component.instance().data.sections["first"].rows["one"].image.is_some());
    assert!(component.instance().data.sections["first"].rows["two"].image.is_some());

    // Typing into a caption of one row sends the whole section back.
    let component = component
        .set("data.sections.first", json!({ "rows": { "one": { "image": one, "caption": "Updated" }, "two": { "image": two, "caption": "" } } }))
        .await?;

    let rows = component.instance().data.sections.remove("first").unwrap().rows;

    assert_eq!(rows["one"].image.as_ref().unwrap().client_name(), "one.jpg");
    assert_eq!(rows["two"].image.as_ref().unwrap().client_name(), "two.jpg");
    assert_eq!(rows["one"].caption, "Updated");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_a_row_added_alongside_a_nested_upload_doesnt_disturb_it
#[laravel::test(app = create)]
async fn a_row_added_alongside_a_nested_upload_doesnt_disturb_it(_app: Application) -> Result<()> {
    storage::fake("local")?;

    let component =
        livewire(NestedFileUploadComponent::default()).await?.upload("data.sections.first.rows.one.image", "one.jpg", image()).await?;

    let one = component.get("data.sections.first.rows.one.image").unwrap();

    // A brand new row arrives next to the existing one.
    let component = component
        .set("data.sections.first", json!({ "rows": { "one": { "image": one, "caption": "" }, "three": { "image": null, "caption": "New row" } } }))
        .await?;

    let rows = component.instance().data.sections.remove("first").unwrap().rows;

    assert_eq!(rows["one"].image.as_ref().unwrap().client_name(), "one.jpg");
    assert_eq!(component.get("data.sections.first.rows.three"), Some(json!({ "image": null, "caption": "New row" })));

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_preview_succeeds_when_the_proxys_forwarded_https_origin_is_not_trusted
#[laravel::test(app = create)]
async fn preview_succeeds_when_the_proxys_forwarded_https_origin_is_not_trusted(app: Application) -> Result<()> {
    storage::fake("local")?;
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?;
    let url = temporary_url(&component).await?;

    // The URL names no scheme or host, so the signature cannot depend on either.
    assert!(url.starts_with("/livewire/preview-file/"), "{url}");

    app.get(&url).await.assert_ok();
    app.get(&url).header("x-forwarded-proto", "https").await.assert_ok();

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_temporary_files_older_than_24_hours_are_cleaned_up_on_every_new_upload
#[laravel::test(app = with_avatars)]
async fn temporary_files_older_than_24_hours_are_cleaned_up_on_every_new_upload(app: Application) -> Result<()> {
    let disk = storage::fake("local")?;
    storage::fake("avatars")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("upload", [json!("uploaded-avatar.png")])
        .await?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("upload", [json!("uploaded-avatar2.png")])
        .await?;

    // 2 files; upstream has 4, each with a meta file.
    assert_eq!(temporary_files(&disk).await?.len(), 2);

    // Make temporary files look 2 days old.
    app.travel(2.days());

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("upload", [json!("uploaded-avatar3.png")])
        .await?;

    assert_eq!(temporary_files(&disk).await?.len(), 1);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_temporary_files_older_than_24_hours_are_not_cleaned_up_if_configuration_specifies
#[laravel::test(app = without_cleanup)]
async fn temporary_files_older_than_24_hours_are_not_cleaned_up_if_configuration_specifies(app: Application) -> Result<()> {
    let disk = storage::fake("local")?;
    storage::fake("avatars")?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("upload", [json!("uploaded-avatar.png")])
        .await?;

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("upload", [json!("uploaded-avatar2.png")])
        .await?;

    assert_eq!(temporary_files(&disk).await?.len(), 2);

    // Make temporary files look 2 days old.
    app.travel(2.days());

    livewire(FileUploadComponent::default())
        .await?
        .upload("photo", "avatar.jpg", image())
        .await?
        .call("upload", [json!("uploaded-avatar3.png")])
        .await?;

    assert_eq!(temporary_files(&disk).await?.len(), 3);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_temporary_files_older_than_24_hours_are_not_cleaned_up_on_every_new_upload_when_using_S3
#[laravel::test(app = with_uploads_on_s3)]
async fn temporary_files_older_than_24_hours_are_not_cleaned_up_on_every_new_upload_when_using_s3(app: Application) -> Result<()> {
    let disk = storage::fake("s3")?;
    storage::fake("avatars")?;

    livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?.call("upload", [json!("uploaded-avatar.png")]).await?;

    livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?.call("upload", [json!("uploaded-avatar2.png")]).await?;

    assert_eq!(temporary_files(&disk).await?.len(), 2);

    // Make temporary files look 2 days old.
    app.travel(2.days());

    livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?.call("upload", [json!("uploaded-avatar3.png")]).await?;

    assert_eq!(temporary_files(&disk).await?.len(), 3);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_the_global_upload_route_middleware_is_configurable
#[laravel::test(app = with_dummy_middleware)]
async fn the_global_upload_route_middleware_is_configurable(app: Application) -> Result<()> {
    storage::fake("local")?;
    let url = signed("/livewire/upload-file", now() + 60);

    app.post(&url).header("x-test", "configurable").attach("files[]", Attachment::fake("a.bin", 1)).await.assert_ok();

    assert!(ran("configurable").contains(&"dummy"));

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_the_global_upload_route_middleware_supports_multiple_middleware
#[laravel::test(app = with_throttle_and_dummy_middleware)]
async fn the_global_upload_route_middleware_supports_multiple_middleware(app: Application) -> Result<()> {
    storage::fake("local")?;
    let url = signed("/livewire/upload-file", now() + 60);

    let response = app.post(&url).header("x-test", "multiple").attach("files[]", Attachment::fake("a.bin", 1)).await;
    response.assert_ok();

    // The real throttle answers with its limit, and both of the test's own ran.
    response.assert_header("x-ratelimit-limit", "60");
    assert!(ran("multiple").contains(&"throttle"));
    assert!(ran("multiple").contains(&"dummy"));

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_the_file_upload_controller_middleware_prepends_the_web_group
#[laravel::test(app = with_throttle_middleware)]
async fn the_file_upload_controller_middleware_prepends_the_web_group(app: Application) -> Result<()> {
    storage::fake("local")?;
    let url = signed("/livewire/upload-file", now() + 60);

    app.post(&url).header("x-test", "prepends").attach("files[]", Attachment::fake("a.bin", 1)).await.assert_ok();

    assert_eq!(ran("prepends"), ["web", "throttle"]);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_the_file_upload_controller_middleware_only_adds_the_web_group_if_absent
#[laravel::test(app = with_throttle_middleware)]
async fn the_file_upload_controller_middleware_only_adds_the_web_group_if_absent(app: Application) -> Result<()> {
    storage::fake("local")?;
    let url = signed("/livewire/upload-file", now() + 60);

    app.post(&url).header("x-test", "if-absent").attach("files[]", Attachment::fake("a.bin", 1)).await.assert_ok();

    // The route is registered in the `web` group, which runs once.
    assert_eq!(ran("if-absent").iter().filter(|middleware| **middleware == "web").count(), 1);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_preview_url_is_stable_over_some_time
#[laravel::test(app = create)]
async fn preview_url_is_stable_over_some_time(app: Application) -> Result<()> {
    storage::fake("local")?;
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?;

    // One minute past the hour, as upstream's 10:01.
    let hour = laravel::now().timestamp().as_second() / 3600 * 3600;
    app.travel_to(laravel::time::Timestamp::from_second(hour + 60).unwrap());

    let first_url = temporary_url(&component).await?;

    app.travel_to(laravel::time::Timestamp::from_second(hour + 5 * 60).unwrap());

    let second_url = temporary_url(&component).await?;

    assert_eq!(first_url, second_url);

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_temporary_file_uploads_guess_correct_mime_during_testing
#[laravel::test(app = create)]
async fn temporary_file_uploads_guess_correct_mime_during_testing(_app: Application) -> Result<()> {
    storage::fake("local")?;

    // PHP declares the fake file as `application/pdf`; here its contents say so.
    let mut pdf = b"%PDF-1.4\n".to_vec();
    pdf.resize(1000 * 1024, b' ');

    livewire(UseProvidedMimeTypeDuringTestingComponent::default())
        .await?
        .upload("photo", "file.png", pdf)
        .await?
        .call("save", [])
        .await?
        .assert_has_error("photo", "mimetypes");

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_temporary_files_are_stored_with_a_fixed_extension
#[laravel::test(app = create)]
async fn temporary_files_are_stored_with_a_fixed_extension(_app: Application) -> Result<()> {
    let disk = storage::fake("local")?;

    let temporary_file =
        livewire(FileUploadComponent::default()).await?.upload("photo", "report.txt", "hello").await?.instance().photo.unwrap();

    assert!(temporary_file.filename().ends_with(".bin"), "{}", temporary_file.filename());
    disk.assert_exists(&format!("livewire-tmp/{}", temporary_file.filename())).await;
    assert_eq!(temporary_file.client_name(), "report.txt");
    assert_eq!(temporary_file.client_extension().as_deref(), Some("txt"));

    Ok(())
}

// upstream: src/Features/SupportFileUploads/UnitTest.php :: test_store_without_disk_uses_default_filesystem_disk_not_temporary_upload_disk
#[laravel::test(app = with_uploads_on_their_own_disk)]
async fn store_without_disk_uses_default_filesystem_disk_not_temporary_upload_disk(_app: Application) -> Result<()> {
    let temporary = storage::fake("tmp-for-tests")?;
    let default = storage::fake("local")?;

    let component = livewire(FileUploadToDefaultDiskComponent::default()).await?.upload("photo", "avatar.jpg", image()).await?.call("save", []).await?;
    temporary.assert_exists(&component.instance().photo.unwrap().path()).await;

    // The file should be on the default disk, not the temporary upload disk.
    default.assert_exists("images/avatar.jpg").await;
    temporary.assert_missing("images/avatar.jpg").await;

    Ok(())
}

// What follows has no upstream test.

#[laravel::test(app = create)]
async fn the_browser_cannot_remove_a_file_the_property_does_not_hold(_app: Application) -> Result<()> {
    let disk = storage::fake("local")?;
    let other = livewire(FileUploadComponent::default()).await?.upload("photo", "theirs.jpg", image()).await?.instance().photo.unwrap();
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "mine.jpg", image()).await?;

    let component = component
        .call("_removeUpload", [json!("photo"), json!(other.filename())])
        .await?
        .assert_not_dispatched("upload:removed")
        .assert_not_set("photo", Value::Null);
    disk.assert_exists(&other.path()).await;

    // Nor one named by a path, or through a property that holds no upload.
    let mine = component.instance().photo.unwrap();
    let component = component
        .call("_removeUpload", [json!("photo"), json!(format!("../livewire-tmp/{}", mine.filename()))])
        .await?
        .assert_not_dispatched("upload:removed")
        .call("_removeUpload", [json!("storedFilename"), json!(mine.filename())])
        .await?
        .assert_not_dispatched("upload:removed")
        .call("_removeUpload", [json!("photos"), json!(mine.filename())])
        .await?
        .assert_not_dispatched("upload:removed");
    disk.assert_exists(&mine.path()).await;
    drop(component);

    Ok(())
}

#[laravel::test(app = create)]
async fn a_forged_or_unsafe_reference_is_refused(_app: Application) -> Result<()> {
    storage::fake("local")?;
    let fresh = async || livewire(FileUploadComponent::default()).await;

    // Unsigned, signed with nothing, and correctly signed names that leave the directory.
    for reference in [
        "livewire-file:secrets.txt".to_owned(),
        "livewire-file::secrets.txt".to_owned(),
        format!("livewire-file:{}:secrets.txt", "0".repeat(64)),
        reference_to(".."),
        reference_to("a/b.png"),
        reference_to("a\\b.png"),
        reference_to(""),
    ] {
        assert!(fresh().await?.set("photo", &reference).await.is_err(), "{reference}");
        assert!(fresh().await?.set("photos", vec![&reference]).await.is_err(), "{reference}");
        let signed = reference.strip_prefix("livewire-file:").unwrap();
        assert!(fresh().await?.call("_finishUpload", [json!("photo"), json!([signed]), json!(false)]).await.is_err(), "{reference}");
    }

    // A signature for one name does not carry over to another.
    let genuine = reference_to("abc.png");
    let moved = genuine.replace("abc.png", "abd.png");
    assert!(fresh().await?.set("photo", moved).await.is_err());

    Ok(())
}

#[laravel::test(app = create)]
async fn a_client_name_cannot_steer_where_the_file_is_stored(_app: Application) -> Result<()> {
    let disk = storage::fake("local")?;

    for name in ["../../evil.png", "..\\evil.png", "/etc/passwd", "a/b/c.png", "..", ".", "evil.png/..", "nul\0.png", ""] {
        let photo = livewire(FileUploadComponent::default()).await?.upload("photo", name, image()).await?.instance().photo.unwrap();

        assert!(!photo.filename().contains(['/', '\\', '\0']), "{name:?} became {:?}", photo.filename());
        assert!(!photo.filename().contains(".."), "{name:?} became {:?}", photo.filename());
        assert!(photo.path().starts_with("livewire-tmp/"));
        disk.assert_exists(&photo.path()).await;
        assert_eq!(photo.client_name(), name);
    }

    Ok(())
}

#[laravel::test(app = create)]
async fn the_upload_endpoint_refuses_expired_and_tampered_urls(app: Application) -> Result<()> {
    storage::fake("local")?;
    let post = async |url: &str| app.post(url).attach("files[]", Attachment::fake_image("me.png", 2, 2)).await.status().as_u16();
    let path = "/livewire/upload-file";

    assert_eq!(post(&signed(path, now() + 60)).await, 200);
    assert_eq!(post(&signed(path, now() - 1)).await, 401);
    assert_eq!(post(path).await, 401);
    // A later expiry under the old signature, a signature for another path, and junk.
    let genuine = signed(path, now() + 60);
    assert_eq!(post(&genuine.replace(&format!("expires={}", now() + 60), &format!("expires={}", now() + 6000))).await, 401);
    let preview = signed("/livewire/preview-file/x.png", now() + 60);
    assert_eq!(post(&preview.replace("/livewire/preview-file/x.png", path)).await, 401);
    assert_eq!(post(&format!("{path}?expires={}&signature=zz", now() + 60)).await, 401);
    assert_eq!(post(&format!("{path}?expires=never&signature=")).await, 401);

    Ok(())
}

#[laravel::test(app = create)]
async fn the_preview_endpoint_refuses_expired_and_tampered_urls(app: Application) -> Result<()> {
    let disk = storage::fake("local")?;
    disk.put("secret.txt", "secret").await?;
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "avatar.png", image()).await?;
    let photo = component.instance().photo.unwrap();
    let other = livewire(FileUploadComponent::default()).await?.upload("photo", "other.png", image()).await?.instance().photo.unwrap();
    let get = async |url: &str| app.get(url).await.status().as_u16();
    let path = format!("/livewire/preview-file/{}", photo.filename());

    assert_eq!(get(&signed(&path, now() + 60)).await, 200);
    assert_eq!(get(&signed(&path, now() - 1)).await, 401);
    assert_eq!(get(&path).await, 401);
    // The signature of one file does not open another, nor a path out of the directory.
    let genuine = signed(&path, now() + 60);
    assert_eq!(get(&genuine.replace(photo.filename(), other.filename())).await, 401);
    assert_ne!(get(&genuine.replace(photo.filename(), "..%2Fsecret.txt")).await, 200);
    assert_ne!(get(&signed("/livewire/preview-file/..%2Fsecret.txt", now() + 60)).await, 200);
    assert_ne!(get(&signed("/livewire/preview-file/../secret.txt", now() + 60)).await, 200);
    // A signed upload URL is not a preview URL.
    let upload = signed("/livewire/upload-file", now() + 60);
    assert_eq!(get(&upload.replace("/livewire/upload-file", &path)).await, 401);

    Ok(())
}

/// PHP: `$this->photo->store('/')` and `store('')`, the root of the disk.
#[derive(Default, Serialize, Deserialize)]
struct StoresAtTheRoot {
    photo: Option<TemporaryUpload>,
    stored: Vec<String>,
}

#[livewire::component]
impl StoresAtTheRoot {
    pub async fn save(&mut self) -> Result<()> {
        let photo = self.photo.as_ref().ok_or_else(|| laravel::abort(500))?;
        self.stored = vec![photo.store("/").await?, photo.store("").await?, photo.store_as("", "named.png").await?];
        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

#[laravel::test(app = create)]
async fn a_file_can_be_stored_at_the_root_of_the_disk(_app: Application) -> Result<()> {
    let disk = storage::fake("local")?;

    let component = livewire(StoresAtTheRoot::default()).await?.upload("photo", "avatar.png", image()).await?.call("save", []).await?;
    let hash_name = component.instance().photo.unwrap().hash_name();

    component.assert_set("stored", [hash_name.as_str(), hash_name.as_str(), "named.png"]);
    disk.assert_exists(&hash_name).await;
    disk.assert_exists("named.png").await;

    Ok(())
}

#[laravel::test(app = create)]
async fn a_file_is_never_previewed_as_something_its_name_does_not_say(app: Application) -> Result<()> {
    storage::fake("local")?;

    // A page named as an image is served as an image, and is not sniffed.
    let component = livewire(FileUploadComponent::default()).await?.upload("photo", "page.png", "<script>alert(1)</script>").await?;
    let response = app.get(&temporary_url(&component).await?).await;
    response.assert_ok().assert_header("content-type", "image/png").assert_header("x-content-type-options", "nosniff");

    // A page named as a page has no preview, even with a signature of this server's own.
    let photo = livewire(FileUploadComponent::default()).await?.upload("photo", "page.html", "<p>").await?.instance().photo.unwrap();
    app.get(signed(&format!("/livewire/preview-file/{}", photo.filename()), now() + 60)).await.assert_status(404);

    Ok(())
}

#[laravel::test(app = with_uploads_on_s3)]
async fn a_single_file_goes_straight_to_the_bucket(_app: Application) -> Result<()> {
    let s3 = storage::fake("s3")?;
    let files = json!([{ "name": "avatar.jpg", "size": 29, "type": "image/jpeg" }]);

    let component = livewire(FileUploadComponent::default()).await?.call("_startUpload", [json!("photo"), files, json!(false)]).await?;
    let payload = component.effects()["dispatches"][0]["params"]["payload"].clone();
    assert_eq!(component.effects()["dispatches"][0]["name"], "upload:generatedSignedUrlForS3");
    assert_eq!(component.effects()["dispatches"][0]["params"]["name"], "photo");
    let (_, filename) = payload["path"].as_str().unwrap().split_once(':').unwrap();
    assert!(payload["url"].as_str().unwrap().contains(&format!("livewire-tmp/{filename}")), "{payload}");
    assert!(payload["headers"].is_object());

    // The browser puts the file there and reports the path it was given.
    s3.put(&format!("livewire-tmp/{filename}"), image()).await?;
    let component = component.call("_finishUpload", [json!("photo"), json!([payload["path"]]), json!(false)]).await?;
    let photo = component.instance().photo.unwrap();
    assert_eq!(photo.client_name(), "avatar.jpg");
    // The file is renamed after what was really put there.
    assert_eq!(photo.filename().split("-meta").next(), filename.split("-meta").next());
    assert_eq!(photo.facts().kind.as_deref(), Some("png"));
    s3.assert_exists(&photo.path()).await;

    Ok(())
}

#[laravel::test(app = with_uploads_on_s3)]
async fn a_file_sent_straight_to_the_bucket_is_validated_by_what_it_is(_app: Application) -> Result<()> {
    let s3 = storage::fake("s3")?;

    // The browser says one byte, and then puts a 5 MB PNG at the URL it was given.
    let files = json!([{ "name": "avatar.png", "size": 1, "type": "image/png" }]);
    let component = livewire(FileUploadComponent::default()).await?.call("_startUpload", [json!("photo"), files, json!(false)]).await?;
    let payload = component.effects()["dispatches"][0]["params"]["payload"].clone();
    let (_, filename) = payload["path"].as_str().unwrap().split_once(':').unwrap();
    s3.put(&format!("livewire-tmp/{filename}"), png(10, 10, 5000)).await?;

    let component = component.call("_finishUpload", [json!("photo"), json!([payload["path"]]), json!(false)]).await?;

    // It is an image (`updatedPhoto` checks `image|max:300`), and it is far over 300 kilobytes.
    let component = component.assert_has_no_error_rule("photo", "image").assert_has_error("photo", "max");
    component.call("validateUpload", []).await?.assert_has_error("photo", "max");

    Ok(())
}
