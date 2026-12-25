//! End-to-end tests of a page built into a directory: [`run`] serves the [`Site`] and opens it in
//! headless Chrome, and the test uses it through a [`Page`], which a crate testing a particular
//! page wraps in what an operator does there.
//!
//! Chrome is driven by the chromedriver matching it, which is downloaded and cached in the user's
//! cache directory, unless the environment variable `E2E_CHROMEDRIVER` names one to use instead.
//! Each test starts a chromedriver of its own; one that `E2E_CHROMEDRIVER` names picks its port
//! itself, which tests running at the same time cannot get mixed up over.
//! With `E2E_NO_SANDBOX` set to anything but `0`, Chrome runs without its sandbox, for a container
//! that may not create the user namespaces the sandbox needs.
//!
//! A test fails if the page logs an error, or if it is not accessible at its end, as
//! [`Page::check_accessibility`] finds out. A failing test saves a screenshot of the page and a
//! report on it, see [`failures`].
//!
//! With the environment variable `E2E_HEADED` set to anything but `0`, Chrome opens a window, which
//! shows what a test does; `E2E_LINGER` set to a number of seconds then keeps it open that long
//! after the test, whether it passed or failed, and `E2E_PAUSE` pauses that long after each action
//! of a [`Page`].

use std::{
    ffi::OsString,
    fmt::Debug,
    fs, io,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use axum::Router;
use futures_util::{FutureExt, StreamExt};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
pub use thirtyfour;
use thirtyfour::{
    BrowserLogEntry, By, CapabilitiesHelper, ChromiumLikeCapabilities, DesiredCapabilities,
    ElementId, LoggingPrefsLogLevel, WebDriver, WebElement, WindowHandle,
    bidi::events::UserPromptOpened,
    common::command::{Command, ExtensionCommand},
    error::{WebDriverError, WebDriverErrorInner, WebDriverResult},
    extensions::query::{ElementPollerWithTimeout, ElementQuery, ElementQueryable},
    stringmatch::Needle,
    testing::{
        Artifact, FailureArtifactCollector, FailureArtifactConfig, FailureArtifacts,
        run_browser_test,
    },
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::TcpListener,
    process::Child,
    sync::oneshot,
    task::JoinHandle,
};
use tower_http::services::ServeDir;

/// How long a query waits for what it looks for, and how often it looks.
const TIMEOUT: Duration = Duration::from_secs(5);
const INTERVAL: Duration = Duration::from_millis(20);
/// How long the page may take to start: its WebAssembly, unoptimized for the tests, takes seconds
/// to load and compile on a busy machine, as where every test runs a browser of its own.
const STARTUP: Duration = Duration::from_secs(30);

/// The version of axe-core that checks accessibility, where it is downloaded from, and the SHA-256
/// of what is downloaded.
const AXE_VERSION: &str = "4.14.0";
const AXE_URL: &str = "https://cdn.jsdelivr.net/npm/axe-core@4.14.0/axe.min.js";
const AXE_SHA256: &str = "20c09fe157a8a34a30e241aaa1fcdade657734f08ab379ecfbeb7d45cc46e878";

/// The rules of axe-core that are checked: those of WCAG 2.1, levels A and AA.
const AXE_TAGS: &str = "['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']";

/// The invisible marks that isolate the writing direction of a value in a translated text (U+2068
/// and U+2069), which a test comparing texts ignores.
pub const ISOLATION_MARKS: [char; 2] = ['\u{2068}', '\u{2069}'];

/// A page to be tested.
pub struct Site {
    /// The directory the page is built into, with its `index.html`.
    pub dist: PathBuf,
    /// The command that builds the page, which a test without it tells to run.
    pub build: &'static str,
    /// An element the page shows with some text once it runs.
    pub ready: By,
}

/// Runs `test` on the page of `site` freshly opened in a new Chrome, headless unless `E2E_HEADED`
/// says otherwise, with nothing saved yet and preferring English. The chromedriver is the one
/// `E2E_CHROMEDRIVER` names, if any, see the [crate docs](crate).
///
/// A failing test leaves a screenshot of the page and a report in [`failures`].
///
/// # Panics
/// Panics if the page is not built, if `test` fails, if the page logs an error, such as a panic of
/// the WebAssembly, or throws one, or if it is not accessible when `test` has passed, see
/// [`Page::check_accessibility`].
pub async fn run(site: Site, test: impl AsyncFnOnce(Page) -> WebDriverResult<()>) {
    let (url, server) = serve(&site).await;
    let downloads = Arc::new(tempfile::tempdir().expect("a directory for the downloads"));
    let mut capabilities = DesiredCapabilities::chrome();
    if !headed() {
        capabilities.set_headless().unwrap();
    }
    capabilities
        .set_logging_prefs("browser", LoggingPrefsLogLevel::Severe)
        .unwrap();
    // prefers English, whatever the language of the system, so that a page speaking the
    // browser's language does so in English
    capabilities.add_arg("--lang=en-US").unwrap();
    // the size of a laptop's screen, which a page laid out by its width shows everything on
    capabilities.add_arg("--window-size=1280,900").unwrap();
    if flag("E2E_NO_SANDBOX") {
        capabilities.add_arg("--no-sandbox").unwrap();
    }
    // a profile removed with the test, where one chromedriver makes stays behind in the
    // temporary directory, until it fills up and the browser fails to store anything
    let profile = tempfile::tempdir().expect("a directory for the browser's profile");
    capabilities
        .add_arg(&format!("--user-data-dir={}", profile.path().display()))
        .unwrap();
    // downloads into a directory of the test's own, without asking where to (see
    // `Page::expect_download`)
    capabilities
        .add_experimental_option(
            "prefs",
            serde_json::json!({
                "intl.accept_languages": "en-US,en",
                "download.default_directory": downloads.path(),
                "download.prompt_for_download": false,
            }),
        )
        .unwrap();
    // reports the browser asking whether to leave the page (see `Page::leave`), and leaves the
    // question open rather than accepting it
    capabilities.enable_bidi().unwrap();
    capabilities
        .set(
            "unhandledPromptBehavior",
            serde_json::json!({ "beforeUnload": "ignore" }),
        )
        .unwrap();
    let poller = Arc::new(ElementPollerWithTimeout::new(TIMEOUT, INTERVAL));
    let chromedriver = match std::env::var_os("E2E_CHROMEDRIVER") {
        Some(binary) => Some(ChromeDriver::start(binary).await),
        None => None,
    };
    let session = match &chromedriver {
        Some(chromedriver) => {
            WebDriver::builder(&chromedriver.url, capabilities)
                .poller(poller)
                .await
        }
        None => WebDriver::managed(capabilities).poller(poller).await,
    };
    let failures = failures();
    // what is saved there is always of the last run
    if let Err(error) = fs::remove_dir_all(&failures)
        && error.kind() != io::ErrorKind::NotFound
    {
        panic!("cannot remove {}: {error}", failures.display());
    }
    let result = run_browser_test(std::future::ready(session), |driver| async move {
        // reading the browser log empties it, so it is read once below, for the check of errors and
        // for the report alike
        let mut config = FailureArtifactConfig::default();
        config.browser_logs = None;
        let collector = FailureArtifactCollector::with_config(&driver, config);
        let page = Page {
            driver,
            url,
            ready: site.ready,
            downloads,
            server: Arc::new(Mutex::new(Some(server))),
        };
        // a failing expectation panics, after which the page is worth seeing all the more
        let tested = AssertUnwindSafe(async {
            page.open().await?;
            test(page.clone()).await?;
            page.check_accessibility().await
        })
        .catch_unwind()
        .await;
        let log = page.driver.browser_log().await;
        let failed = !matches!(tested, Ok(Ok(())))
            || log
                .as_ref()
                .map_or(true, |log| !page_errors(log).is_empty());
        if failed {
            save(&collector.capture().await, &log, &failures);
        }
        if let Some(linger) = linger() {
            tokio::time::sleep(linger).await;
        }
        match tested {
            Ok(tested) => tested?,
            Err(panic) => panic::resume_unwind(panic),
        }
        let log = log?;
        let errors = page_errors(&log);
        assert!(
            errors.is_empty(),
            "the page must report no errors, got {errors:#?}"
        );
        Ok::<_, WebDriverError>(())
    })
    .await;
    // the browser is gone now
    drop(profile);
    if let Some(chromedriver) = chromedriver {
        chromedriver.stop().await;
    }
    if let Err(error) = result {
        panic!("{error}");
    }
}

/// A chromedriver of the test's own, which picks its port itself (`--port=0`) and says which.
///
/// thirtyfour's manager rather picks a free port, releases it and starts the chromedriver on it,
/// which is ready once something answers there. When two tests running at once pick the same port,
/// the second chromedriver exits, and its test runs on the first one's, until that test ends and
/// stops it: "error sending request …; browser cleanup also failed". So the manager is only used
/// to download a chromedriver, when `E2E_CHROMEDRIVER` names none.
struct ChromeDriver {
    process: Child,
    url: String,
}

impl ChromeDriver {
    /// The line chromedriver writes once it listens, before the port and a full stop.
    const STARTED: &str = "ChromeDriver was started successfully on port ";
    /// The end of the line chromedriver writes before it exits because its port is taken.
    const PORT_TAKEN: &str = "port not available. Exiting...";
    /// How often a chromedriver is started whose port turned out to be taken.
    const ATTEMPTS: usize = 5;

    /// Starts `binary`, and waits until it listens.
    ///
    /// # Panics
    /// Panics if it cannot be started, or exits or takes [`STARTUP`] before it listens.
    async fn start(binary: OsString) -> Self {
        // with `--port=0` chromedriver listens on a port the system picks for IPv4, then on the
        // same port for IPv6, where something else may hold it ("IPv6 port not available.
        // Exiting..."): a chromedriver started anew gets another port
        let mut output = Vec::new();
        for _ in 0..Self::ATTEMPTS {
            match Self::try_start(&binary).await {
                Ok(started) => return started,
                Err(said) => {
                    let taken = said.iter().any(|line| line.ends_with(Self::PORT_TAKEN));
                    output = said;
                    if !taken {
                        break;
                    }
                }
            }
        }
        panic!(
            "{} exited without saying its port, after saying:\n{}",
            binary.display(),
            output.join("\n")
        )
    }

    /// Starts `binary` once: the started chromedriver, or what it said before it exited.
    ///
    /// # Panics
    /// Panics if it cannot be started, or takes [`STARTUP`] before it listens or exits.
    async fn try_start(binary: &OsString) -> Result<Self, Vec<String>> {
        let mut process = tokio::process::Command::new(binary)
            .arg("--port=0")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap_or_else(|error| panic!("cannot start {}: {error}", binary.display()));
        let mut lines = BufReader::new(process.stdout.take().unwrap()).lines();
        let mut said = Vec::new();
        let port = tokio::time::timeout(STARTUP, async {
            while let Some(line) = lines.next_line().await.expect("chromedriver's output") {
                if let Some(port) = line.strip_prefix(Self::STARTED) {
                    return port.trim_end_matches('.').parse::<u16>().ok();
                }
                said.push(line);
            }
            None
        })
        .await
        .unwrap_or_else(|_| panic!("{} did not start in {STARTUP:?}", binary.display()));
        let Some(port) = port else {
            return Err(said);
        };
        // the rest of its output read, so that it never waits for room in the pipe
        tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
        Ok(Self {
            process,
            url: format!("http://127.0.0.1:{port}"),
        })
    }

    /// Stops the chromedriver, once its session has ended.
    async fn stop(mut self) {
        // fails only if it has exited already
        let _ = self.process.kill().await;
    }
}

/// Where an element is shown, in CSS pixels from the window's top left corner, see
/// [`Page::rects_of`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }
}

/// Where [`run`] saves what the page showed when the current test failed: the directory
/// `e2e-failures/<test file>/<test>` in the target directory, with `screenshot.png`, and
/// `report.txt` with the page's URL, source and logs.
pub fn failures() -> PathBuf {
    let target = option_env!("CARGO_TARGET_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../target"),
        PathBuf::from,
    );
    // the binary of an integration test is named after its file, followed by a hash
    let binary = std::env::args()
        .next()
        .map(PathBuf::from)
        .and_then(|binary| Some(binary.file_name()?.to_str()?.to_owned()))
        .unwrap_or_default();
    let file = binary.rsplit_once('-').map_or(&*binary, |(file, _)| file);
    // the test harness names the thread a test runs on after the test
    let test = std::thread::current()
        .name()
        .unwrap_or("unnamed")
        .replace("::", "-");
    target.join("e2e-failures").join(file).join(test)
}

/// The errors the page logged or threw, in the browser `log`.
fn page_errors(log: &[BrowserLogEntry]) -> Vec<&str> {
    log.iter()
        // a failed request, such as the favicon the page has none of, is no error of the page
        .filter(|entry| entry.source.as_deref() != Some("network"))
        .map(|entry| entry.message.as_str())
        .collect()
}

/// Saves `artifacts` and the browser `log` into `dir`, see [`failures`]. A failure to save is only
/// reported, so that it does not hide the failure of the test.
fn save(artifacts: &FailureArtifacts, log: &WebDriverResult<Vec<BrowserLogEntry>>, dir: &Path) {
    let mut report = artifacts.to_string();
    match log {
        Ok(log) => {
            report += &format!("browser log: {} entries\n", log.len());
            for entry in log {
                report += &format!("  [{}] {}\n", entry.level, entry.message);
            }
        }
        Err(error) => report += &format!("browser log: unavailable: {error}\n"),
    }
    let saved = fs::create_dir_all(dir)
        .and_then(|()| match &artifacts.screenshot {
            Artifact::Captured(png) => fs::write(dir.join("screenshot.png"), png),
            _ => Ok(()),
        })
        .and_then(|()| fs::write(dir.join("report.txt"), report));
    match saved {
        Ok(()) => eprintln!("what the page showed is saved in {}", dir.display()),
        Err(error) => eprintln!(
            "cannot save what the page showed in {}: {error}",
            dir.display()
        ),
    }
}

/// Whether Chrome is to open a window, as the environment variable `E2E_HEADED` says.
fn headed() -> bool {
    flag("E2E_HEADED")
}

/// Whether the environment variable `name` is set to anything but `0`.
fn flag(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|value| !value.is_empty() && value != "0")
}

/// How long the window stays open after a test, as the environment variable `E2E_LINGER` says.
///
/// # Panics
/// Panics if `E2E_LINGER` is no number of seconds.
fn linger() -> Option<Duration> {
    watching_for("E2E_LINGER")
}

/// How long a test pauses after each action, as the environment variable `E2E_PAUSE` says.
///
/// # Panics
/// Panics if `E2E_PAUSE` is no number of seconds.
fn pause() -> Option<Duration> {
    watching_for("E2E_PAUSE")
}

/// The number of seconds the environment variable `name` says, which only a window opened by
/// `E2E_HEADED` is watched for.
///
/// # Panics
/// Panics if `name` is no number of seconds.
fn watching_for(name: &str) -> Option<Duration> {
    if !headed() {
        return None;
    }
    let seconds = std::env::var(name).ok()?;
    let seconds = seconds
        .parse()
        .unwrap_or_else(|_| panic!("{name} must be a number of seconds, not {seconds:?}"));
    Some(Duration::from_secs_f64(seconds))
}

/// Serves the built page of `site` on a port of its own, so that each test has its own storage,
/// and returns its URL and the server. The server runs as long as the test's runtime, unless it is
/// stopped.
async fn serve(site: &Site) -> (String, Server) {
    assert!(
        site.dist.join("index.html").is_file(),
        "the page must be built first: `{}`",
        site.build
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = Router::new().fallback_service(ServeDir::new(&site.dist));
    let (stop, stopped) = oneshot::channel();
    let running = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                _ = stopped.await;
            })
            .await
    });
    (format!("http://{address}/"), Server { stop, running })
}

/// The server of the page, see [`serve`].
struct Server {
    stop: oneshot::Sender<()>,
    running: JoinHandle<io::Result<()>>,
}

/// The source of axe-core, downloaded once and cached in the user's cache directory.
///
/// # Panics
/// Panics if it is neither cached nor can be downloaded, or what is downloaded is not what was
/// expected.
async fn axe_source() -> &'static str {
    static SOURCE: OnceLock<String> = OnceLock::new();
    if let Some(source) = SOURCE.get() {
        return source;
    }
    let cache = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("tournament-e2e")
        .join(format!("axe-core-{AXE_VERSION}.min.js"));
    let source = match tokio::fs::read_to_string(&cache).await {
        Ok(source) if sha256(&source) == AXE_SHA256 => source,
        _ => {
            let source = download_axe().await;
            assert_eq!(
                sha256(&source),
                AXE_SHA256,
                "axe-core downloaded from {AXE_URL} must be the one expected"
            );
            // written to a file of its own first, since tests running at the same time may write
            // it too
            let partial = cache.with_extension(format!("{}.partial", std::process::id()));
            let cached = async {
                tokio::fs::create_dir_all(cache.parent().expect("a file has a parent")).await?;
                tokio::fs::write(&partial, &source).await?;
                tokio::fs::rename(&partial, &cache).await
            }
            .await;
            if let Err(error) = cached {
                eprintln!("cannot cache axe-core in {}: {error}", cache.display());
            }
            source
        }
    };
    SOURCE.get_or_init(|| source)
}

/// Downloads axe-core, trying again a few times after a failure, as a request to the CDN now and
/// then fails on CI's runners.
///
/// # Panics
/// Panics with every failure if no attempt succeeds.
async fn download_axe() -> String {
    const ATTEMPTS: u32 = 5;
    let mut failures = Vec::new();
    for attempt in 1..=ATTEMPTS {
        let downloaded = async {
            reqwest::get(AXE_URL)
                .await?
                .error_for_status()?
                .text()
                .await
        }
        .await;
        match downloaded {
            Ok(source) => return source,
            Err(error) => {
                // reqwest's `Display` leaves out why, e.g. which connection failed how
                let mut why = error.to_string();
                let mut source = std::error::Error::source(&error);
                while let Some(cause) = source {
                    why.push_str(&format!(": {cause}"));
                    source = cause.source();
                }
                failures.push(why);
            }
        }
        if attempt < ATTEMPTS {
            tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
        }
    }
    panic!(
        "cannot download axe-core from {AXE_URL}:\n{}",
        failures.join("\n")
    );
}

fn sha256(text: &str) -> String {
    Sha256::digest(text)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// WebDriver's Get Computed Label of an element: its accessible name, which thirtyfour has no
/// method for.
#[derive(Debug)]
struct ComputedLabel(ElementId);

impl ExtensionCommand for ComputedLabel {
    fn parameters_json(&self) -> Option<serde_json::Value> {
        None
    }

    // the method of the crate http, which thirtyfour takes and reqwest re-exports
    fn method(&self) -> reqwest::Method {
        reqwest::Method::GET
    }

    fn endpoint(&self) -> Arc<str> {
        format!("/element/{}/computedlabel", self.0).into()
    }
}

/// The page under test, as a WebDriver session.
///
/// After each of its actions (opening, reloading or leaving the page), a test pauses as long as
/// `E2E_PAUSE` says, see the [crate docs](crate); so should every action of a type wrapping it,
/// with [`Page::pause`].
#[derive(Clone)]
pub struct Page {
    pub driver: WebDriver,
    /// Where the page is served.
    url: String,
    /// See [`Site::ready`].
    ready: By,
    /// Where the browser downloads files to, removed with the last clone.
    downloads: Arc<TempDir>,
    /// The server of the page, `None` once [`Page::go_offline`] stopped it.
    server: Arc<Mutex<Option<Server>>>,
}

impl Page {
    /// Opens the page, and waits until it runs.
    pub async fn open(&self) -> WebDriverResult<()> {
        self.driver.goto(&self.url).await?;
        self.ready().await?;
        Self::pause().await;
        Ok(())
    }

    /// Opens the page with `fragment` after the `#` of its URL, loading it anew once what it
    /// began writing to IndexedDB is written, and waits until it runs.
    pub async fn open_at(&self, fragment: &str) -> WebDriverResult<()> {
        self.expect_written().await?;
        // from another page: going to a URL that differs only after the `#` would stay on the
        // page, which may change the `#` again before a reload would read it
        self.driver.goto("about:blank").await?;
        self.driver.goto(format!("{}#{fragment}", self.url)).await?;
        self.ready().await?;
        Self::pause().await;
        Ok(())
    }

    /// Puts `fragment` after the `#` of the URL as a link of the page does, which the page
    /// follows without loading anew.
    pub async fn go_to_fragment(&self, fragment: &str) -> WebDriverResult<()> {
        self.driver.goto(format!("{}#{fragment}", self.url)).await?;
        Self::pause().await;
        Ok(())
    }

    /// Goes back in the history of the tab, as the browser's back button does.
    pub async fn back(&self) -> WebDriverResult<()> {
        self.driver.back().await?;
        Self::pause().await;
        Ok(())
    }

    /// What the URL has after its `#`, without it.
    pub async fn fragment(&self) -> WebDriverResult<String> {
        let url = self.driver.current_url().await?;
        Ok(url.fragment().unwrap_or_default().to_owned())
    }

    /// Reloads the page once what it began writing to IndexedDB is written, and waits until it
    /// runs.
    pub async fn reload(&self) -> WebDriverResult<()> {
        self.expect_written().await?;
        self.driver.refresh().await?;
        self.ready().await?;
        Self::pause().await;
        Ok(())
    }

    /// Waits until every transaction the page began on its IndexedDB databases is done: leaving
    /// the page aborts one still running, e.g. a save right after the action shown.
    ///
    /// # Panics
    /// Panics if a database cannot be read.
    async fn expect_written(&self) -> WebDriverResult<()> {
        // IndexedDB runs a transaction only after those begun before it over the same stores, so
        // one over every store, begun now, completes after them
        let failed = self
            .driver
            .execute_async(
                r#"
                const done = arguments[arguments.length - 1];
                const finished = (request, event) => new Promise((resolve, reject) => {
                    request[event] = () => resolve(request.result);
                    request.onerror = request.onabort = () => reject(request.error);
                });
                (async () => {
                    for (const { name } of await indexedDB.databases()) {
                        const database = await finished(indexedDB.open(name), "onsuccess");
                        const stores = [...database.objectStoreNames];
                        if (stores.length > 0) {
                            await finished(database.transaction(stores, "readonly"), "oncomplete");
                        }
                        database.close();
                    }
                })().then(() => done(null), (error) => done(String(error)));
                "#,
                Vec::new(),
            )
            .await?
            .json()
            .clone();
        if let Some(failed) = failed.as_str() {
            panic!("the page's databases cannot be read: {failed}");
        }
        Ok(())
    }

    /// Leaves the page by reloading it, and returns whether the browser asked first. Asked, it
    /// stays on the page.
    ///
    /// # Panics
    /// Panics if the page is neither left nor asked about in time.
    pub async fn leave(&self) -> WebDriverResult<bool> {
        let bidi = self.driver.bidi().await?;
        let mut asked = bidi.subscribe::<UserPromptOpened>().await?;
        // marks the page, which the reloaded one is not; reloading from a timer returns before the
        // browser asks
        self.driver
            .execute(
                "window.leaving = true; setTimeout(() => location.reload())",
                Vec::new(),
            )
            .await?;
        let start = Instant::now();
        while start.elapsed() < TIMEOUT {
            if let Ok(Some(prompt)) = tokio::time::timeout(INTERVAL, asked.next()).await
                && prompt.prompt_type == "beforeunload"
            {
                // shows the question, then stays
                Self::pause().await;
                bidi.browsing_context()
                    .handle_user_prompt(prompt.context, Some(false), None)
                    .await?;
                Self::pause().await;
                return Ok(true);
            }
            // fails while the browser asks, which the next round finds out
            if let Ok(left) = self
                .driver
                .execute("return window.leaving === undefined", Vec::new())
                .await
                && left.json().as_bool() == Some(true)
            {
                self.ready().await?;
                Self::pause().await;
                return Ok(false);
            }
        }
        panic!("the page must be left, or the browser ask first");
    }

    /// The tab in use, to come back to with [`Page::switch_to`].
    pub async fn tab(&self) -> WebDriverResult<WindowHandle> {
        self.driver.window().await
    }

    /// Opens the page at the URL it is at now in a new tab, uses that tab from now on, and waits
    /// until the page runs there. Returns the new tab.
    pub async fn open_tab(&self) -> WebDriverResult<WindowHandle> {
        let url = self.driver.current_url().await?;
        let tab = self.driver.new_tab().await?;
        self.driver.switch_to_window(tab.clone()).await?;
        self.driver.goto(url.as_str()).await?;
        self.ready().await?;
        Self::pause().await;
        Ok(tab)
    }

    /// Uses the tab `tab` from now on.
    pub async fn switch_to(&self, tab: &WindowHandle) -> WebDriverResult<()> {
        self.driver.switch_to_window(tab.clone()).await?;
        Self::pause().await;
        Ok(())
    }

    /// Closes the tab in use, and uses the tab `then` from now on.
    pub async fn close_tab(&self, then: &WindowHandle) -> WebDriverResult<()> {
        self.driver.close_window().await?;
        self.switch_to(then).await
    }

    /// Stops serving the page, as if the network were gone: from now on the browser cannot connect
    /// to where the page was served, and gets only what it kept of it.
    ///
    /// # Panics
    /// Panics if the server does not stop in time, or was stopped before.
    pub async fn go_offline(&self) {
        let Server { stop, running } = self
            .server
            .lock()
            .unwrap()
            .take()
            .expect("the page is served until it goes offline");
        _ = stop.send(());
        // waits for the connections still open to close
        tokio::time::timeout(TIMEOUT, running)
            .await
            .expect("the server must stop in time")
            .expect("the server does not panic")
            .expect("the server serves until stopped");
        Self::pause().await;
    }

    /// Waits until everything the page loaded from where it is served, the page itself included,
    /// is in the browser's cache storage, where a service worker keeps it for [offline
    /// use](Page::go_offline).
    ///
    /// # Panics
    /// Panics if it is not in time, with what is missing.
    pub async fn expect_kept_offline(&self) -> WebDriverResult<()> {
        let start = Instant::now();
        loop {
            let missing = self
                .driver
                .execute_async(
                    r##"
                    const done = arguments[arguments.length - 1];
                    const urls = [location.href.split("#")[0]]
                        .concat(performance.getEntriesByType("resource").map((entry) => entry.name))
                        .filter((url) => new URL(url).origin === location.origin);
                    Promise.all(urls.map((url) => caches.match(url)))
                        .then((kept) => done(urls.filter((url, i) => !kept[i])));
                    "##,
                    Vec::new(),
                )
                .await?
                .json()
                .clone();
            if missing.as_array().is_some_and(Vec::is_empty) {
                return Ok(());
            }
            if start.elapsed() > TIMEOUT {
                panic!("the page must be kept for offline use, but misses {missing:#}");
            }
            tokio::time::sleep(INTERVAL).await;
        }
    }

    /// Waits until the browser can install the page as an app, as Chrome's DevTools tell.
    ///
    /// # Panics
    /// Panics if it cannot in time, with why not.
    pub async fn expect_installable(&self) -> WebDriverResult<()> {
        let start = Instant::now();
        loop {
            let errors = self
                .driver
                .cdp()
                .send_raw("Page.getInstallabilityErrors", serde_json::json!({}))
                .await?["installabilityErrors"]
                .clone();
            if errors.as_array().is_some_and(Vec::is_empty) {
                return Ok(());
            }
            if start.elapsed() > TIMEOUT {
                panic!("the page must be installable, but is not: {errors:#}");
            }
            tokio::time::sleep(INTERVAL).await;
        }
    }

    /// Waits until the first element `selector` finds is wholly within the window, not covered at
    /// its middle by another one, e.g. a bar staying on top.
    ///
    /// # Panics
    /// Panics if it is not in time, with where it is.
    pub async fn expect_in_view(&self, selector: &str) -> WebDriverResult<()> {
        let start = Instant::now();
        loop {
            let found = self
                .driver
                .execute(
                    r"
                    const element = document.querySelector(arguments[0]);
                    if (!element) return 'nowhere';
                    const box = element.getBoundingClientRect();
                    // a fraction of a pixel out is rounding
                    const inside = box.top >= -1 && box.left >= -1
                        && box.bottom <= window.innerHeight + 1
                        && box.right <= window.innerWidth + 1;
                    const top = document.elementFromPoint(
                        box.left + box.width / 2, box.top + box.height / 2);
                    const under = top?.outerHTML.slice(0, 80);
                    return inside && (element === top || element.contains(top))
                        ? null
                        : `at ${box.top}..${box.bottom} of ${window.innerHeight}, under ${under}`;
                    ",
                    vec![serde_json::json!(selector)],
                )
                .await?
                .convert::<Option<String>>()?;
            let Some(found) = found else {
                return Ok(());
            };
            if start.elapsed() > TIMEOUT {
                panic!("{selector} must be in view, but is {found}");
            }
            tokio::time::sleep(INTERVAL).await;
        }
    }

    /// Waits until the page's title, which its tab shows, is `title`, character by character.
    ///
    /// # Panics
    /// Panics if it is not in time, with the title it has.
    pub async fn expect_title(&self, title: &str) -> WebDriverResult<()> {
        let start = Instant::now();
        loop {
            let found = self.driver.title().await?;
            if found == title {
                return Ok(());
            }
            if start.elapsed() > TIMEOUT {
                panic!("the title must be {title:?}, but is {found:?}");
            }
            tokio::time::sleep(INTERVAL).await;
        }
    }

    /// Waits until the browser has downloaded the file `name`, and returns where it is.
    ///
    /// # Panics
    /// Panics if it has not in time, with the files downloaded instead.
    pub async fn expect_download(&self, name: &str) -> WebDriverResult<PathBuf> {
        let path = self.downloads.path().join(name);
        let start = Instant::now();
        // the browser downloads into a file of another name, and renames it when done
        while !path.is_file() {
            if start.elapsed() > TIMEOUT {
                let found: Vec<_> = fs::read_dir(self.downloads.path())
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.file_name())
                    .collect();
                panic!("the browser must download {name:?}, but downloaded {found:?}");
            }
            tokio::time::sleep(INTERVAL).await;
        }
        Ok(path)
    }

    /// Shows the page in a window of `width` × `height` CSS pixels, e.g. a phone's 360 × 740.
    pub async fn resize(&self, width: u32, height: u32) -> WebDriverResult<()> {
        self.driver.set_window_rect(0, 0, width, height).await?;
        Self::pause().await;
        Ok(())
    }

    /// Scrolls the page down by `pixels` CSS pixels, or up for a negative number, as far as it
    /// goes.
    pub async fn scroll_by(&self, pixels: i64) -> WebDriverResult<()> {
        self.driver
            .execute(
                "window.scrollBy(0, arguments[0]);",
                vec![serde_json::json!(pixels)],
            )
            .await?;
        Self::pause().await;
        Ok(())
    }

    /// Where the top of the first element the CSS selector `selector` finds is on the page, in CSS
    /// pixels from the page's top, whatever is scrolled.
    ///
    /// # Panics
    /// Panics if there is no such element.
    pub async fn top_of(&self, selector: &str) -> WebDriverResult<f64> {
        let top = self
            .driver
            .execute(
                "const element = document.querySelector(arguments[0]);
                return element ? element.getBoundingClientRect().top + window.scrollY : null;",
                vec![serde_json::json!(selector)],
            )
            .await?
            .convert::<Option<f64>>()?;
        Ok(top.unwrap_or_else(|| panic!("{selector} must find an element")))
    }

    /// Tells the page that it is printed, as the browser does, and lays it out so: `@media print`
    /// matches from now on.
    pub async fn emulate_print(&self) -> WebDriverResult<()> {
        self.driver
            .execute("window.dispatchEvent(new Event('beforeprint'));", vec![])
            .await?;
        self.emulate_media("print").await
    }

    /// Tells the page that it was printed, and lays it out as on screen again, after
    /// [`emulate_print`](Self::emulate_print).
    pub async fn emulate_screen(&self) -> WebDriverResult<()> {
        self.driver
            .execute("window.dispatchEvent(new Event('afterprint'));", vec![])
            .await?;
        self.emulate_media("").await
    }

    /// How many sheets of upright A4 the page takes when printed.
    pub async fn printed_sheets(&self) -> WebDriverResult<u64> {
        let pdf = self
            .driver
            .cdp()
            .send_raw(
                "Page.printToPDF",
                // in inches
                serde_json::json!({ "paperWidth": 8.27, "paperHeight": 11.69 }),
            )
            .await?;
        self.driver
            .execute(
                r"return atob(arguments[0]).match(/\/Type\s*\/Page\b/g).length;",
                vec![pdf["data"].clone()],
            )
            .await?
            .convert()
    }

    async fn emulate_media(&self, media: &str) -> WebDriverResult<()> {
        self.driver
            .cdp()
            .send_raw(
                "Emulation.setEmulatedMedia",
                serde_json::json!({ "media": media }),
            )
            .await?;
        Self::pause().await;
        Ok(())
    }

    /// Makes the page ask for less motion, as the system's setting does: `(prefers-reduced-motion:
    /// reduce)` matches from now on.
    pub async fn emulate_reduced_motion(&self) -> WebDriverResult<()> {
        self.driver
            .cdp()
            .send_raw(
                "Emulation.setEmulatedMedia",
                serde_json::json!({
                    "features": [{ "name": "prefers-reduced-motion", "value": "reduce" }],
                }),
            )
            .await?;
        Self::pause().await;
        Ok(())
    }

    /// Makes the page take the pointer for a finger, as on a phone or a tablet: `(pointer: coarse)`
    /// matches from now on.
    ///
    /// # Panics
    /// Panics if the browser does not take it so.
    pub async fn emulate_touch_screen(&self) -> WebDriverResult<()> {
        let cdp = self.driver.cdp();
        cdp.send_raw(
            "Emulation.setTouchEmulationEnabled",
            serde_json::json!({ "enabled": true, "maxTouchPoints": 5 }),
        )
        .await?;
        cdp.send_raw(
            "Emulation.setEmitTouchEventsForMouse",
            serde_json::json!({ "enabled": true, "configuration": "mobile" }),
        )
        .await?;
        let coarse = self
            .driver
            .execute(
                "return matchMedia('(pointer: coarse)').matches;",
                Vec::new(),
            )
            .await?
            .convert::<bool>()?;
        assert!(coarse, "the browser must take the pointer for a finger");
        Self::pause().await;
        Ok(())
    }

    /// Taps the middle of the first element the CSS selector `selector` finds with a finger, as on
    /// a touch screen, whatever lies on top of it there taking the tap: the finger is down for
    /// `held`, and the browser makes the click once it is lifted.
    ///
    /// # Panics
    /// Panics if there is no such element.
    pub async fn tap(&self, selector: &str, held: std::time::Duration) -> WebDriverResult<()> {
        let [left, top, right, bottom] = self.rects_of(selector).await?.first().map_or_else(
            || panic!("{selector} must find an element"),
            |rect| [rect.left, rect.top, rect.right, rect.bottom],
        );
        let point =
            serde_json::json!({ "x": f64::midpoint(left, right), "y": f64::midpoint(top, bottom) });
        let cdp = self.driver.cdp();
        cdp.send_raw(
            "Input.dispatchTouchEvent",
            serde_json::json!({ "type": "touchStart", "touchPoints": [point] }),
        )
        .await?;
        tokio::time::sleep(held).await;
        cdp.send_raw(
            "Input.dispatchTouchEvent",
            serde_json::json!({ "type": "touchEnd", "touchPoints": [] }),
        )
        .await?;
        Self::pause().await;
        Ok(())
    }

    /// The computed value of the CSS property `property` of the first element the CSS selector
    /// `selector` finds, e.g. `"rgb(255, 255, 255)"` for `"background-color"`.
    ///
    /// # Panics
    /// Panics if there is no such element.
    pub async fn style_of(&self, selector: &str, property: &str) -> WebDriverResult<String> {
        let value = self
            .driver
            .execute(
                "const element = document.querySelector(arguments[0]);
                return element ? getComputedStyle(element).getPropertyValue(arguments[1]) : null;",
                vec![serde_json::json!(selector), serde_json::json!(property)],
            )
            .await?
            .convert::<Option<String>>()?;
        Ok(value.unwrap_or_else(|| panic!("{selector} must find an element")))
    }

    /// Where each element the CSS selector `selector` finds is shown, in the order of the page.
    pub async fn rects_of(&self, selector: &str) -> WebDriverResult<Vec<Rect>> {
        let rects: Vec<[f64; 4]> = self
            .driver
            .execute(
                "return [...document.querySelectorAll(arguments[0])].map((element) => {
                    const rect = element.getBoundingClientRect();
                    return [rect.left, rect.top, rect.right, rect.bottom];
                });",
                vec![serde_json::json!(selector)],
            )
            .await?
            .convert()?;
        Ok(rects
            .into_iter()
            .map(|[left, top, right, bottom]| Rect {
                left,
                top,
                right,
                bottom,
            })
            .collect())
    }

    /// Whether the page is higher than its window, so that it scrolls, and how wide its body is
    /// laid out, without the room of a scroll bar, in CSS pixels.
    pub async fn scrolling_and_width(&self) -> WebDriverResult<(bool, f64)> {
        self.driver
            .execute(
                "const root = document.documentElement;
                return [root.scrollHeight > root.clientHeight,
                        document.body.getBoundingClientRect().width];",
                Vec::new(),
            )
            .await?
            .convert()
    }

    /// Checks that the text of each element the CSS selector `selector` finds is on one line.
    ///
    /// # Panics
    /// Panics if one wraps, with its text and the number of its lines.
    pub async fn expect_single_lines(&self, selector: &str) -> WebDriverResult<()> {
        let wrapped = self
            .driver
            .execute(
                r#"
                return [...document.querySelectorAll(arguments[0])].flatMap((element) => {
                    const range = document.createRange();
                    range.selectNodeContents(element);
                    // a line's boxes share their top, give or take rounding
                    const tops = new Set([...range.getClientRects()]
                        .filter((box) => box.width > 0)
                        .map((box) => Math.round(box.top)));
                    return tops.size > 1 ? [{ text: element.textContent, lines: tops.size }] : [];
                });
                "#,
                vec![serde_json::Value::from(selector)],
            )
            .await?
            .json()
            .clone();
        assert!(
            wrapped.as_array().is_some_and(Vec::is_empty),
            "{selector} must keep each text on one line, but {wrapped:#}"
        );
        Ok(())
    }

    /// Checks that the page is no wider than its window, so that it does not scroll sideways: what
    /// is wider has to scroll inside an element of its own.
    ///
    /// # Panics
    /// Panics if it is wider, with the widths and the elements reaching beyond the window.
    pub async fn expect_no_sideways_scroll(&self) -> WebDriverResult<()> {
        let found = self
            .driver
            .execute(
                r#"
                const root = document.documentElement;
                const reaches = (element) =>
                    element.getBoundingClientRect().right > root.clientWidth + 0.5;
                const beyond = [...document.querySelectorAll("body *")]
                    .filter(reaches)
                    // the innermost, which are the cause
                    .filter((element) => ![...element.children].some(reaches))
                    .slice(0, 5)
                    .map((element) => element.outerHTML.slice(0, 120));
                return { page: root.scrollWidth, window: root.clientWidth, beyond };
                "#,
                Vec::new(),
            )
            .await?
            .json()
            .clone();
        assert!(
            found["page"].as_f64() <= found["window"].as_f64(),
            "the page must be no wider than its window, but is {found:#}"
        );
        Ok(())
    }

    /// Checks that each element the CSS selector `selector` finds is at least as wide as each word
    /// of the text it shows, so that it breaks no word; a hyphen ends a word, since a line may
    /// break after it.
    ///
    /// # Panics
    /// Panics if one is narrower, with its text, its width and the words wider than it.
    pub async fn expect_room_for_words(&self, selector: &str) -> WebDriverResult<()> {
        let narrow = self
            .driver
            .execute(
                r#"
                const measure = document.createElement("span");
                measure.style.cssText =
                    "position: absolute; visibility: hidden; white-space: nowrap";
                document.body.append(measure);
                const narrow = [...document.querySelectorAll(arguments[0])].flatMap((element) => {
                    const style = getComputedStyle(element);
                    measure.style.font = style.font;
                    measure.style.letterSpacing = style.letterSpacing;
                    const width = element.clientWidth
                        - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
                    const wider = element.innerText.split(/\s+|(?<=-)/).filter((word) => {
                        measure.textContent = word;
                        return measure.getBoundingClientRect().width > width + 0.5;
                    });
                    return wider.length ? [{ text: element.innerText, width, wider }] : [];
                });
                measure.remove();
                return narrow;
                "#,
                vec![serde_json::Value::from(selector)],
            )
            .await?
            .json()
            .clone();
        assert!(
            narrow.as_array().is_some_and(Vec::is_empty),
            "{selector} must have room for each word, but {narrow:#}"
        );
        Ok(())
    }

    /// Pauses as long as `E2E_PAUSE` says, after an action.
    pub async fn pause() {
        if let Some(pause) = pause() {
            tokio::time::sleep(pause).await;
        }
    }

    /// Waits until the page runs, which shows some text in [`Site::ready`].
    async fn ready(&self) -> WebDriverResult<()> {
        self.query(self.ready.clone())
            .wait(STARTUP, INTERVAL)
            .without_text("")
            .first()
            .await?;
        Ok(())
    }

    /// Checks the page as it is now with axe-core, against the rules of WCAG 2.1 at levels A and
    /// AA, once what it animates has come to rest, e.g. a dialog fading in. [`run`] checks every
    /// page at the end of its test.
    ///
    /// # Panics
    /// Panics with what violates them, if anything does, or if axe-core cannot be downloaded, see
    /// the [crate docs](crate).
    pub async fn check_accessibility(&self) -> WebDriverResult<()> {
        let source = axe_source().await;
        self.driver
            .execute(
                format!("if (typeof axe === 'undefined') {{ {source} }}"),
                Vec::new(),
            )
            .await?;
        let violations = self
            .driver
            .execute(
                // the colours of what fades in would be measured half way otherwise; an animation
                // cancelled meanwhile counts as done, one that never ends is not waited for
                format!(
                    "return Promise.all(document.getAnimations()
                            .filter(animation => animation.effect
                                && animation.effect.getComputedTiming().endTime !== Infinity)
                            .map(animation => animation.finished.catch(() => {{}})))
                        .then(() => axe.run(document, {{
                            runOnly: {{ type: 'tag', values: {AXE_TAGS} }},
                        }}))
                        .then(results => results.violations.map(violation => ({{
                            rule: violation.id,
                            help: violation.help,
                            elements: violation.nodes.map(node => node.target.join(' ')),
                        }})))"
                ),
                Vec::new(),
            )
            .await?
            .json()
            .clone();
        let violations = violations
            .as_array()
            .expect("axe-core returns a list of violations");
        assert!(
            violations.is_empty(),
            "the page must be accessible, but violates {violations:#?}"
        );
        Ok(())
    }

    /// Waits until an element `by` finds has `text`.
    ///
    /// # Panics
    /// Panics if none does in time, with what the first one has instead.
    pub async fn expect_text<N>(&self, by: By, text: N) -> WebDriverResult<()>
    where
        N: Needle + Debug + Clone + Send + Sync + 'static,
    {
        let expected = format!("the text {text:?}");
        self.expect(by, |query| query.with_text(text), &expected)
            .await
    }

    /// Waits until the elements `by` finds have `texts`, in this order, ignoring the
    /// [`ISOLATION_MARKS`] in them.
    ///
    /// # Panics
    /// Panics if they do not in time, with the texts they have instead.
    pub async fn expect_texts(&self, by: By, texts: &[&str]) -> WebDriverResult<()> {
        self.expect_texts_of(by, &[texts]).await
    }

    /// Waits until the elements `by` finds have one of `alternatives` as their texts, as
    /// [`Self::expect_texts`] does with one, e.g. a result read from either side of a match.
    ///
    /// # Panics
    /// Panics if they do not in time, with the texts they have instead.
    pub async fn expect_texts_of(&self, by: By, alternatives: &[&[&str]]) -> WebDriverResult<()> {
        self.expect_read(by, alternatives, "texts", async |element| {
            element.text().await
        })
        .await
    }

    /// Waits until the elements `by` finds have the accessible names `names`, in this order,
    /// ignoring the [`ISOLATION_MARKS`] in them: what Chrome tells assistive technology each is
    /// called (WebDriver's Get Computed Label). A table cell, for one, is called what its content
    /// says, without what is `aria-hidden`, which is what a screen reader says of it.
    ///
    /// # Panics
    /// Panics if they do not in time, with the names they have instead.
    pub async fn expect_accessible_names(&self, by: By, names: &[&str]) -> WebDriverResult<()> {
        self.expect_read(by, &[names], "accessible names", async |element| {
            let label = ComputedLabel(element.element_id());
            element
                .handle()
                .cmd(Command::ExtensionCommand(Box::new(label)))
                .await?
                .value()
        })
        .await
    }

    /// Waits until what `read` reads of each element `by` finds, ignoring the [`ISOLATION_MARKS`],
    /// is one of `alternatives`, which are the `what` of the elements, e.g. their texts.
    ///
    /// # Panics
    /// Panics if it is not in time, with what is read instead.
    async fn expect_read(
        &self,
        by: By,
        alternatives: &[&[&str]],
        what: &str,
        read: impl AsyncFn(&WebElement) -> WebDriverResult<String>,
    ) -> WebDriverResult<()> {
        let start = Instant::now();
        loop {
            let mut found = Vec::new();
            for element in self.driver.find_all(by.clone()).await? {
                match read(&element).await {
                    Ok(text) => found.push(text.replace(ISOLATION_MARKS, "")),
                    // replaced by the page since it was found, so looked for again
                    Err(error)
                        if matches!(*error, WebDriverErrorInner::StaleElementReference(_)) =>
                    {
                        found.clear();
                        break;
                    }
                    Err(error) => return Err(error),
                }
            }
            if alternatives.iter().any(|texts| found == *texts) {
                return Ok(());
            }
            if start.elapsed() > TIMEOUT {
                match alternatives {
                    [texts] => panic!("{by} must find the {what} {texts:?}, but finds {found:?}"),
                    _ => panic!("{by} must find one of {alternatives:?}, but finds {found:?}"),
                }
            }
            tokio::time::sleep(INTERVAL).await;
        }
    }

    /// Starts a query for the elements `by` finds, as thirtyfour's `WebDriver::query` does, but
    /// one where an element the page replaced while a filter (`with_text`, `and_displayed`, ...)
    /// read it does not match, so that a query waiting for an element polls on rather than failing.
    /// Every query of a test goes through it.
    pub fn query(&self, by: By) -> ElementQuery {
        // thirtyfour fails the whole query on a stale element otherwise; the option is read as
        // each filter is added, so it is set before
        self.driver.query(by).ignore_errors(true)
    }

    /// Waits until the query for `by` that `refine` narrows down finds an element, which is what is
    /// `expected`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what the first element `by` finds has instead.
    pub async fn expect(
        &self,
        by: By,
        refine: impl FnOnce(ElementQuery) -> ElementQuery,
        expected: &str,
    ) -> WebDriverResult<()> {
        if refine(self.query(by.clone())).first().await.is_ok() {
            return Ok(());
        }
        let found = match self.driver.find(by.clone()).await {
            Ok(element) => format!(
                "the text {:?}, class {:?} and value {:?}",
                element.text().await?,
                element.class_name().await?,
                element.prop("value").await?,
            ),
            Err(_) => "nothing".to_owned(),
        };
        panic!("{by} must have {expected}, but has {found}");
    }

    /// Waits until `script`, run with `args`, returns `null`, saying what is wrong otherwise: for a
    /// check of how the page looks, which may still change after the action before it.
    ///
    /// # Panics
    /// Panics if it does not in time, with what the page must be, `expected`, and what the script
    /// returned last.
    pub async fn expect_script(
        &self,
        script: &str,
        args: Vec<serde_json::Value>,
        expected: &str,
    ) -> WebDriverResult<()> {
        let start = Instant::now();
        loop {
            let wrong = self
                .driver
                .execute(script, args.clone())
                .await?
                .json()
                .clone();
            if wrong.is_null() {
                return Ok(());
            }
            if start.elapsed() > TIMEOUT {
                let wrong = wrong
                    .as_str()
                    .map_or_else(|| format!("{wrong:#}"), str::to_owned);
                panic!("{expected}, but {wrong}");
            }
            tokio::time::sleep(INTERVAL).await;
        }
    }
}
