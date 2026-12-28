//! Doctor unit tests (scripted health on [`kas_app::testing::FakeConnector`]).

use crate::doctor::{collect_report, collect_report_with_setup, format_report};
use kas_app::testing::{
    FakeArtifactFetcher, FakeConnector, FakeInstallPlanner, FakeSettingsRepo, InMemorySecretStore,
    RecordingEventBus, ScriptedProviderSetup,
};
use kas_app::{
    AgentConnector, AgentSession, AppResult, ArtifactFetcher, BinarySource, DoctorReport, EventBus,
    EventSink, InstallPlanner, LaunchSpec, ModelOption, ProviderAvailability, ProviderHealth,
    ProviderInfo, ProviderInstallPorts, ProviderSetupService, SecretStore, SettingsRepo,
    ToolHealth,
};
use kas_domain::ProviderId;
use std::{collections::HashMap, path::PathBuf, sync::Arc};

struct ScriptedConnector {
    inner: FakeConnector,
    health: HashMap<ProviderId, ProviderHealth>,
}

impl ScriptedConnector {
    fn new(entries: Vec<(ProviderInfo, ProviderHealth)>) -> Self {
        let inner = FakeConnector::new();
        let mut health = HashMap::new();
        for (info, snapshot) in entries {
            inner.register_info(info.clone());
            health.insert(info.id.clone(), snapshot);
        }
        Self { inner, health }
    }
}

#[async_trait::async_trait]
impl AgentConnector for ScriptedConnector {
    async fn start(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        self.inner.start(spec, sink).await
    }

    async fn check(&self, provider: &ProviderId) -> ProviderHealth {
        if let Some(health) = self.health.get(provider) {
            return health.clone();
        }
        self.inner.check(provider).await
    }

    fn supports_mcp(&self, provider: &ProviderId) -> bool {
        self.inner.supports_mcp(provider)
    }

    fn providers(&self) -> Vec<ProviderInfo> {
        self.inner.providers()
    }

    fn models(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>> {
        self.inner.models(provider)
    }
}

fn id(raw: &str) -> ProviderId {
    ProviderId::new(raw).expect("provider id")
}

fn snapshot(provider: &str, installed: bool) -> ProviderHealth {
    ProviderHealth {
        provider: id(provider),
        installed,
        version: installed.then(|| "1".into()),
        logged_in: Some(installed),
        problems: if installed {
            Vec::new()
        } else {
            vec!["missing".into()]
        },
        fix_hint: None,
    }
}

fn listed(provider: &str, supports_mcp: bool) -> ProviderInfo {
    listed_with(provider, supports_mcp, ProviderAvailability::Available)
}

fn listed_with(
    provider: &str,
    supports_mcp: bool,
    availability: ProviderAvailability,
) -> ProviderInfo {
    ProviderInfo {
        id: id(provider),
        display_name: provider.to_owned(),
        supports_mcp,
        availability,
        skills_dir: None,
        env_deny: None,
    }
}

fn provider_ids(report: &DoctorReport) -> Vec<String> {
    report
        .providers
        .iter()
        .map(|item| item.provider.as_str().to_owned())
        .collect()
}

fn git_tool(installed: bool) -> ToolHealth {
    ToolHealth {
        name: "git".into(),
        installed,
        version: installed.then(|| "git version test".into()),
        fix_hint: (!installed).then(|| "not on PATH".into()),
    }
}

#[tokio::test]
async fn collect_report_all_healthy_is_ok() {
    let connector = ScriptedConnector::new(vec![
        (listed("cursor", true), snapshot("cursor", true)),
        (listed("claude", true), snapshot("claude", true)),
    ]);
    let report = collect_report(&connector).await;
    assert_eq!(provider_ids(&report), ["claude", "cursor"]);
    let supports = |provider: &ProviderId| connector.supports_mcp(provider);
    let (_lines, ok) = format_report(&report, supports);
    assert!(ok, "all MCP providers healthy and git present");
}

#[tokio::test]
async fn collect_report_skips_planned_providers() {
    let connector = ScriptedConnector::new(vec![
        (listed("claude", true), snapshot("claude", true)),
        (
            listed_with("codex", false, ProviderAvailability::Planned),
            snapshot("codex", false),
        ),
    ]);
    let report = collect_report(&connector).await;
    assert_eq!(provider_ids(&report), ["claude"]);
}

#[tokio::test]
async fn collect_report_only_non_mcp_healthy_is_not_ok() {
    let connector = ScriptedConnector::new(vec![
        (listed("local", false), snapshot("local", true)),
        (listed("claude", true), snapshot("claude", false)),
    ]);
    let report = collect_report(&connector).await;
    let supports = |provider: &ProviderId| connector.supports_mcp(provider);
    let (lines, ok) = format_report(&report, supports);
    assert!(!ok, "coordinator requires a healthy MCP provider");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("provider local") && line.contains("ok")),
        "lines: {lines:?}"
    );
}

#[test]
fn format_report_all_healthy_is_ok() {
    let report = DoctorReport {
        providers: vec![snapshot("claude", true), snapshot("cursor", true)],
        tools: vec![git_tool(true)],
    };
    assert!(format_report(&report, |_| true).1);
}

#[test]
fn format_report_only_non_mcp_healthy_is_not_ok() {
    let report = DoctorReport {
        providers: vec![snapshot("local", true), snapshot("claude", false)],
        tools: vec![git_tool(true)],
    };
    let ok = format_report(&report, |provider| provider.as_str() == "claude").1;
    assert!(!ok);
}

#[test]
fn a_provider_that_was_never_installed_is_not_a_failure() {
    let mut absent = snapshot("cursor", false);
    absent.installed = false;
    let report = DoctorReport {
        providers: vec![snapshot("claude", true), absent],
        tools: vec![git_tool(true)],
    };

    let (lines, ok) = format_report(&report, |_| true);

    assert!(ok);
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("provider cursor: not installed")),
        "{lines:?}"
    );
    assert!(!lines.iter().any(|line| line.contains("FAIL")), "{lines:?}");
}

#[test]
fn format_report_git_missing_is_not_ok() {
    let report = DoctorReport {
        providers: vec![snapshot("claude", true)],
        tools: vec![git_tool(false)],
    };
    assert!(!format_report(&report, |_| true).1);
    let with_git = DoctorReport {
        providers: vec![snapshot("claude", true)],
        tools: vec![git_tool(true)],
    };
    assert!(format_report(&with_git, |provider| provider.as_str() == "claude").1);
}

#[tokio::test]
async fn collect_report_with_setup_fills_logged_in_and_version() {
    let path = PathBuf::from("/opt/kas/claude");
    let connector = Arc::new(ScriptedConnector::new(vec![(
        listed("claude", true),
        ProviderHealth {
            provider: id("claude"),
            installed: true,
            version: Some("old".into()),
            logged_in: None,
            problems: Vec::new(),
            fix_hint: None,
        },
    )]));
    let setup_port = Arc::new(ScriptedProviderSetup::new());
    setup_port.set_found(vec![(path.clone(), BinarySource::UserInstall)]);
    setup_port.set_logged_in(true, None);
    setup_port.set_version(Some("2.1.4".into()));
    let settings = Arc::new(FakeSettingsRepo::new());
    settings
        .save_provider_binary(&id("claude"), &path)
        .await
        .expect("save binary");
    let secrets = Arc::new(InMemorySecretStore::new());
    let bus = Arc::new(RecordingEventBus::new());
    let planner = Arc::new(FakeInstallPlanner::new());
    let fetcher = Arc::new(FakeArtifactFetcher::new());
    let temp = tempfile::tempdir().expect("temp");
    let setup = ProviderSetupService::new(
        Arc::clone(&connector) as Arc<dyn AgentConnector>,
        Arc::clone(&setup_port) as Arc<dyn kas_app::ProviderSetup>,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        Arc::clone(&bus) as Arc<dyn EventBus>,
        ProviderInstallPorts {
            planner: Arc::clone(&planner) as Arc<dyn InstallPlanner>,
            fetcher: Arc::clone(&fetcher) as Arc<dyn ArtifactFetcher>,
            providers_root: temp.path().join("providers"),
        },
    );
    let report = collect_report_with_setup(connector.as_ref(), Some(&setup)).await;
    assert_eq!(report.providers.len(), 1);
    let health = &report.providers[0];
    assert_eq!(health.logged_in, Some(true));
    assert_eq!(health.version.as_deref(), Some("2.1.4"));
}

#[tokio::test]
async fn semantic_search_line_says_when_this_computer_cannot_run_it() {
    let dir = tempfile::tempdir().unwrap();
    let embedder =
        kas_embed::LocalEmbedder::new(crate::memory_settings::local_embedder_config(dir.path()))
            .without_model();
    for enabled in [false, true] {
        assert_eq!(
            crate::doctor::semantic_line(enabled, &embedder).await,
            "Semantic search: not available on this computer; keyword search still works"
        );
    }
}

#[tokio::test]
async fn semantic_search_line_is_off_without_settings() {
    if !kas_embed::LOCAL_MODEL_AVAILABLE {
        return;
    }
    let dir = tempfile::tempdir().expect("temp");
    let line = crate::doctor::semantic_search_line_for(dir.path()).await;
    assert_eq!(line, "Semantic search: off");
}

#[tokio::test]
async fn semantic_search_line_is_on_before_download() {
    if !kas_embed::LOCAL_MODEL_AVAILABLE {
        return;
    }
    let dir = tempfile::tempdir().expect("temp");
    crate::memory_settings::save_semantic_search(dir.path(), true).expect("save");
    let line = crate::doctor::semantic_search_line_for(dir.path()).await;
    assert_eq!(line, "Semantic search: on (model not downloaded)");
}

fn sample_view(
    profile: kas_app::DeviceProfile,
    source: kas_app::ProfileSource,
    background: kas_app::BackgroundGate,
) -> kas_app::ResourceView {
    kas_app::ResourceView {
        facts: kas_app::HostFacts {
            logical_cpus: 10,
            ram_total_bytes: 32 << 30,
            on_battery: Some(false),
            has_battery: true,
            desktop_session: true,
            container: false,
        },
        detected: kas_app::DeviceProfile::Personal,
        budget: kas_app::ResourceBudget {
            profile,
            source,
            heavy_cap: 1,
            background_threads: 2,
            reserve_cpu_percent: 25,
            reserve_ram_percent: 20,
        },
        limits_mode: kas_app::LimitsMode::Auto,
        limits: kas_app::CommandLimits::default(),
        auto_limits: kas_app::CommandLimits::default(),
        background,
        fast_indexing: true,
        light_lane: true,
        index_pace: kas_app::IndexPace::Throttled,
    }
}

#[test]
fn resources_line_formats_personal_and_dedicated() {
    let personal = sample_view(
        kas_app::DeviceProfile::Personal,
        kas_app::ProfileSource::Detected,
        kas_app::BackgroundGate::Run { threads: 2 },
    );
    assert_eq!(
        crate::doctor::format_resources_line(&personal),
        "Resources: personal (detected) · 10 CPUs · 32 GB · heavy cap 1 · background on"
    );
    let dedicated = sample_view(
        kas_app::DeviceProfile::Dedicated,
        kas_app::ProfileSource::User,
        kas_app::BackgroundGate::Run { threads: 5 },
    );
    assert_eq!(
        crate::doctor::format_resources_line(&dedicated),
        "Resources: dedicated (user) · 10 CPUs · 32 GB · heavy cap 1 · background on"
    );
}

#[test]
fn resources_line_formats_paused_gate() {
    let paused = sample_view(
        kas_app::DeviceProfile::Personal,
        kas_app::ProfileSource::Detected,
        kas_app::BackgroundGate::Paused {
            reason: kas_app::PauseReason::OnBattery,
        },
    );
    assert_eq!(
        crate::doctor::format_resources_line(&paused),
        "Resources: personal (detected) · 10 CPUs · 32 GB · heavy cap 1 · background paused (on battery)"
    );
}

#[test]
fn storage_line_without_cached_report() {
    assert_eq!(
        crate::doctor_storage::format_storage_line("Demo", None),
        "Storage Demo: not scanned yet"
    );
}

#[test]
fn storage_line_with_cached_report() {
    let report = kas_domain::StorageReport {
        project: kas_domain::ProjectId::from_uuid(uuid::Uuid::from_u128(1)),
        root: std::path::PathBuf::from("/tmp/demo/.kas"),
        total_bytes: 12_400_000_000,
        free_bytes: 9_100_000_000,
        auto_bytes: 1_200_000_000,
        keep_bytes: 2_100_000_000,
        items: Vec::new(),
        scanned_at: time::OffsetDateTime::UNIX_EPOCH,
        volume_free_bytes: 0,
        volume_total_bytes: 0,
        scanning: false,
    };
    assert_eq!(
        crate::doctor_storage::format_storage_line("Demo", Some(&report)),
        "Storage Demo: 12.4 GB (free 9.1 GB, auto 1.2 GB, keep 2.1 GB)"
    );
}
