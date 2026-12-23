//! Pure text rendering of the launchd plist, systemd unit and Task Scheduler XML.

use super::{LAUNCHD_LABEL, ServiceSpec, TASK_NAME, unix_join};
use crate::update::SUPERVISED_FLAG;

/// Escapes text for an XML element body.
pub(super) fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

/// The arguments the unit runs: the spec's own, plus the flag that tells the daemon a unit
/// supervises it (so it restarts after an update by exiting with code 75).
fn unit_args(spec: &ServiceSpec) -> Vec<String> {
    let mut args = spec.args.clone();
    if !args.iter().any(|arg| arg == SUPERVISED_FLAG) {
        args.push(SUPERVISED_FLAG.to_owned());
    }
    args
}

fn words(spec: &ServiceSpec) -> Vec<String> {
    std::iter::once(spec.exe.to_string_lossy().into_owned())
        .chain(unit_args(spec))
        .collect()
}

pub(super) fn plist(spec: &ServiceSpec) -> String {
    let arguments = words(spec).iter().fold(String::new(), |mut acc, word| {
        acc.push_str("\t\t<string>");
        acc.push_str(&xml_escape(word));
        acc.push_str("</string>\n");
        acc
    });
    let environment = if spec.env.is_empty() {
        String::new()
    } else {
        let pairs = spec
            .env
            .iter()
            .fold(String::new(), |mut acc, (key, value)| {
                for text in ["\t\t<key>", &xml_escape(key), "</key>\n\t\t<string>"] {
                    acc.push_str(text);
                }
                acc.push_str(&xml_escape(value));
                acc.push_str("</string>\n");
                acc
            });
        format!("\t<key>EnvironmentVariables</key>\n\t<dict>\n{pairs}\t</dict>\n")
    };
    let log = |name: &str| xml_escape(&unix_join(&spec.log_dir, name).to_string_lossy());
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
\t<key>Label</key>\n\
\t<string>{LAUNCHD_LABEL}</string>\n\
\t<key>ProgramArguments</key>\n\
\t<array>\n{arguments}\t</array>\n\
{environment}\
\t<key>RunAtLoad</key>\n\
\t<true/>\n\
\t<key>KeepAlive</key>\n\
\t<true/>\n\
\t<key>StandardOutPath</key>\n\
\t<string>{}</string>\n\
\t<key>StandardErrorPath</key>\n\
\t<string>{}</string>\n\
</dict>\n\
</plist>\n",
        log("kas.out.log"),
        log("kas.err.log"),
    )
}

/// Quotes one `ExecStart` word: always double-quoted, `\`, `"`, `%` and `$` escaped.
fn systemd_word(word: &str) -> String {
    let mut out = String::from("\"");
    for ch in word.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '%' => out.push_str("%%"),
            '$' => out.push_str("$$"),
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

pub(super) fn systemd(spec: &ServiceSpec, system_user: Option<&str>) -> String {
    let exec_start = words(spec)
        .iter()
        .map(|word| systemd_word(word))
        .collect::<Vec<_>>()
        .join(" ");
    let env_file = unix_join(&spec.data_dir, "service.env")
        .to_string_lossy()
        .replace('%', "%%")
        .replace(' ', "\\x20");
    let mut environment = String::new();
    for (key, value) in &spec.env {
        environment.push_str("Environment=");
        environment.push_str(&systemd_word(&format!("{key}={value}")));
        environment.push('\n');
    }
    let user_line = system_user.map_or_else(String::new, |user| format!("User={user}\n"));
    let target = if system_user.is_some() {
        "multi-user.target"
    } else {
        "default.target"
    };
    format!(
        "[Unit]\n\
Description=Kolot Agent Space daemon\n\
After=network-online.target\n\
\n\
[Service]\n\
Type=simple\n\
{user_line}ExecStart={exec_start}\n\
{environment}\
EnvironmentFile=-{env_file}\n\
Restart=on-failure\n\
RestartSec=5\n\
\n\
[Install]\n\
WantedBy={target}\n"
    )
}

/// Quotes one argument for the Windows command line stored in the task.
fn windows_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains(|c: char| c.is_whitespace() || c == '"') {
        return arg.to_owned();
    }
    format!("\"{}\"", arg.replace('"', "\\\""))
}

pub(super) fn task_xml(spec: &ServiceSpec) -> String {
    let arguments = unit_args(spec)
        .iter()
        .map(|arg| windows_arg(arg))
        .collect::<Vec<_>>()
        .join(" ");
    let command = xml_escape(&spec.exe.to_string_lossy());
    let arguments = xml_escape(&arguments);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n\
<Task version=\"1.4\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\n\
  <RegistrationInfo>\n\
    <Description>{TASK_NAME}</Description>\n\
  </RegistrationInfo>\n\
  <Triggers>\n\
    <LogonTrigger>\n\
      <Enabled>true</Enabled>\n\
    </LogonTrigger>\n\
  </Triggers>\n\
  <Principals>\n\
    <Principal id=\"Author\">\n\
      <LogonType>InteractiveToken</LogonType>\n\
      <RunLevel>LeastPrivilege</RunLevel>\n\
    </Principal>\n\
  </Principals>\n\
  <Settings>\n\
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\n\
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\n\
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\n\
    <StartWhenAvailable>true</StartWhenAvailable>\n\
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\n\
    <RestartOnFailure>\n\
      <Interval>PT1M</Interval>\n\
      <Count>999</Count>\n\
    </RestartOnFailure>\n\
  </Settings>\n\
  <Actions Context=\"Author\">\n\
    <Exec>\n\
      <Command>{command}</Command>\n\
      <Arguments>{arguments}</Arguments>\n\
    </Exec>\n\
  </Actions>\n\
</Task>\n"
    )
}
