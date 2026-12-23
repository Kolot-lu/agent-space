//! The steps each OS needs to install, remove, start and stop the daemon service.

use super::{Cmd, SYSTEMD_UNIT, ServiceKind, ServiceManager, ServiceSpec, Step, TASK_NAME};
use crate::RuntimeError;
use std::path::Path;

impl ServiceManager<'_> {
    /// Steps that write the unit and start the service; running it twice replaces the unit.
    ///
    /// # Errors
    /// Fails when launchd needs a user id that is unknown.
    pub fn install_steps(&self, spec: &ServiceSpec) -> Result<Vec<Step>, RuntimeError> {
        let path = self.unit_path(&spec.data_dir);
        let replaced = path.exists();
        let text = self.kind.render(spec, &self.env.user);
        let write = Step::Write(path.clone(), self.kind.encode(&text));
        let path_text = path.to_string_lossy().into_owned();
        Ok(match self.kind {
            ServiceKind::Launchd => {
                let domain = self.launchd_domain()?;
                vec![
                    Step::TryRun(Cmd::new("launchctl", &["bootout", &domain, &path_text])),
                    write,
                    Step::Run(Cmd::new("launchctl", &["bootstrap", &domain, &path_text])),
                ]
            }
            ServiceKind::SystemdUser | ServiceKind::SystemdSystem => {
                let mut steps = vec![
                    write,
                    Step::Run(self.systemctl(&["daemon-reload"])),
                    Step::Run(self.systemctl(&["enable", "--now", SYSTEMD_UNIT])),
                ];
                if replaced {
                    steps.push(Step::Run(self.systemctl(&["try-restart", SYSTEMD_UNIT])));
                }
                steps
            }
            ServiceKind::TaskScheduler => vec![
                write,
                Step::Run(Self::schtasks(&[
                    "/Create", "/XML", &path_text, "/TN", TASK_NAME, "/F",
                ])),
                Step::Run(Self::schtasks(&["/Run", "/TN", TASK_NAME])),
            ],
        })
    }

    /// Steps that stop the service and remove its unit; the data directory stays.
    ///
    /// # Errors
    /// Fails when launchd needs a user id that is unknown.
    pub fn uninstall_steps(&self, data_dir: &Path) -> Result<Vec<Step>, RuntimeError> {
        let path = self.unit_path(data_dir);
        let stop = Step::TryRun(self.one_command(data_dir, ["bootout", "disable --now", "/End"])?);
        Ok(match self.kind {
            ServiceKind::Launchd => vec![stop, Step::Remove(path)],
            ServiceKind::SystemdUser | ServiceKind::SystemdSystem => vec![
                stop,
                Step::Remove(path),
                Step::Run(self.systemctl(&["daemon-reload"])),
            ],
            ServiceKind::TaskScheduler => vec![
                stop,
                Step::Run(Self::schtasks(&["/Delete", "/TN", TASK_NAME, "/F"])),
                Step::Remove(path),
            ],
        })
    }

    /// Steps that start an installed service.
    ///
    /// # Errors
    /// Fails when launchd needs a user id that is unknown.
    pub fn start_steps(&self, data_dir: &Path) -> Result<Vec<Step>, RuntimeError> {
        Ok(vec![Step::Run(
            self.one_command(data_dir, ["bootstrap", "start", "/Run"])?,
        )])
    }

    /// Steps that stop a running service (launchd: unload it, so `KeepAlive` does not restart it).
    ///
    /// # Errors
    /// Fails when launchd needs a user id that is unknown.
    pub fn stop_steps(&self, data_dir: &Path) -> Result<Vec<Step>, RuntimeError> {
        Ok(vec![Step::Run(
            self.one_command(data_dir, ["bootout", "stop", "/End"])?,
        )])
    }

    /// One command that acts on the service; `verbs` are the launchd, systemd and Task
    /// Scheduler words (systemd's may hold several, split on spaces).
    fn one_command(&self, data_dir: &Path, verbs: [&str; 3]) -> Result<Cmd, RuntimeError> {
        let [launchd, systemd, task] = verbs;
        Ok(match self.kind {
            ServiceKind::Launchd => {
                let path = self.unit_path(data_dir).to_string_lossy().into_owned();
                Cmd::new("launchctl", &[launchd, &self.launchd_domain()?, &path])
            }
            ServiceKind::SystemdUser | ServiceKind::SystemdSystem => {
                let mut words: Vec<&str> = systemd.split(' ').collect();
                words.push(SYSTEMD_UNIT);
                self.systemctl(&words)
            }
            ServiceKind::TaskScheduler => Self::schtasks(&[task, "/TN", TASK_NAME]),
        })
    }
}
