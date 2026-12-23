#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::{ServiceKind, ServiceSpec};
use std::path::PathBuf;

fn spec() -> ServiceSpec {
    ServiceSpec {
        exe: PathBuf::from("/opt/my apps/kas"),
        args: vec!["serve".into(), "--data-dir".into(), "/data/a & b".into()],
        data_dir: PathBuf::from("/data/a & b"),
        log_dir: PathBuf::from("/data/a & b/logs"),
        env: Vec::new(),
    }
}

#[test]
fn plist_text_escapes_space_and_ampersand() {
    let text = ServiceKind::Launchd.render(&spec(), "me");
    let expected = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\">
<dict>
\t<key>Label</key>
\t<string>lu.kolot.kas.daemon</string>
\t<key>ProgramArguments</key>
\t<array>
\t\t<string>/opt/my apps/kas</string>
\t\t<string>serve</string>
\t\t<string>--data-dir</string>
\t\t<string>/data/a &amp; b</string>
\t\t<string>--supervised</string>
\t</array>
\t<key>RunAtLoad</key>
\t<true/>
\t<key>KeepAlive</key>
\t<true/>
\t<key>StandardOutPath</key>
\t<string>/data/a &amp; b/logs/kas.out.log</string>
\t<key>StandardErrorPath</key>
\t<string>/data/a &amp; b/logs/kas.err.log</string>
</dict>
</plist>
";
    assert_eq!(text, expected);
}

#[test]
fn systemd_user_unit_text_quotes_every_word() {
    let text = ServiceKind::SystemdUser.render(&spec(), "me");
    let expected = "[Unit]
Description=Kolot Agent Space daemon
After=network-online.target

[Service]
Type=simple
ExecStart=\"/opt/my apps/kas\" \"serve\" \"--data-dir\" \"/data/a & b\" \"--supervised\"
EnvironmentFile=-/data/a\\x20&\\x20b/service.env
Restart=on-failure
RestartSec=5

[Install]
WantedBy=default.target
";
    assert_eq!(text, expected);
}

#[test]
fn systemd_system_unit_has_user_and_multi_user_target() {
    let text = ServiceKind::SystemdSystem.render(&spec(), "deploy");
    assert!(text.contains("\nUser=deploy\nExecStart="), "{text}");
    assert!(text.ends_with("WantedBy=multi-user.target\n"), "{text}");
}

#[test]
fn systemd_word_escapes_quote_percent_and_dollar() {
    let mut spec = spec();
    spec.args = vec!["a\"b".into(), "50%".into(), "$HOME".into()];
    let text = ServiceKind::SystemdUser.render(&spec, "me");
    assert!(
        text.contains("\"a\\\"b\" \"50%%\" \"$$HOME\" \"--supervised\""),
        "{text}"
    );
}

#[test]
fn task_xml_text_escapes_space_and_ampersand() {
    let text = ServiceKind::TaskScheduler.render(&spec(), "me");
    let expected = "<?xml version=\"1.0\" encoding=\"UTF-16\"?>
<Task version=\"1.4\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">
<RegistrationInfo>
<Description>KAS daemon</Description>
</RegistrationInfo>
<Triggers>
<LogonTrigger>
<Enabled>true</Enabled>
</LogonTrigger>
</Triggers>
<Principals>
<Principal id=\"Author\">
<LogonType>InteractiveToken</LogonType>
<RunLevel>LeastPrivilege</RunLevel>
</Principal>
</Principals>
<Settings>
<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
<StartWhenAvailable>true</StartWhenAvailable>
<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
<RestartOnFailure>
<Interval>PT1M</Interval>
<Count>999</Count>
</RestartOnFailure>
</Settings>
<Actions Context=\"Author\">
<Exec>
<Command>/opt/my apps/kas</Command>
<Arguments>serve --data-dir &quot;/data/a &amp; b&quot; --supervised</Arguments>
</Exec>
</Actions>
</Task>
";
    assert_eq!(text, expected);
}

#[test]
fn task_file_is_utf16_with_bom() {
    let bytes = ServiceKind::TaskScheduler.encode("ab");
    assert_eq!(bytes, vec![0xFF, 0xFE, b'a', 0, b'b', 0]);
    assert_eq!(ServiceKind::Launchd.encode("ab"), b"ab".to_vec());
}

fn with_path() -> ServiceSpec {
    ServiceSpec {
        env: vec![("PATH".into(), "/opt/x y/bin:/usr/bin&co".into())],
        ..spec()
    }
}

#[test]
fn plist_carries_the_path_environment() {
    let text = ServiceKind::Launchd.render(&with_path(), "me");
    let expected = "\t</array>
\t<key>EnvironmentVariables</key>
\t<dict>
\t\t<key>PATH</key>
\t\t<string>/opt/x y/bin:/usr/bin&amp;co</string>
\t</dict>
\t<key>RunAtLoad</key>";
    assert!(text.contains(expected), "{text}");
}

#[test]
fn systemd_unit_carries_the_path_environment() {
    let text = ServiceKind::SystemdUser.render(&with_path(), "me");
    let expected = "Environment=\"PATH=/opt/x y/bin:/usr/bin&co\"\nEnvironmentFile=";
    assert!(text.contains(expected), "{text}");
}

#[test]
fn task_xml_ignores_the_environment() {
    let plain = ServiceKind::TaskScheduler.render(&spec(), "me");
    assert_eq!(ServiceKind::TaskScheduler.render(&with_path(), "me"), plain);
}

#[test]
fn every_unit_runs_the_daemon_with_the_supervised_flag_once() {
    let mut spec = spec();
    for kind in [
        ServiceKind::Launchd,
        ServiceKind::SystemdUser,
        ServiceKind::SystemdSystem,
        ServiceKind::TaskScheduler,
    ] {
        assert_eq!(
            kind.render(&spec, "me").matches("--supervised").count(),
            1,
            "{kind:?}"
        );
    }
    spec.args.push("--supervised".into());
    assert_eq!(
        ServiceKind::SystemdUser
            .render(&spec, "me")
            .matches("--supervised")
            .count(),
        1
    );
}
