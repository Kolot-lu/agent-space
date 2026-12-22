//! The notify service: event loop, switches and fan-out to channels.

use super::channel::{EventChannel, NotifyChannel};
use super::notice::{Notice, NoticeKind};
use super::prefs::{EnabledKinds, NotifyPrefsStore};
use super::source::{Draft, Source};
use super::text::cap;
use super::throttle::{Admit, Throttle};
use crate::ports::{AutonomyRepo, QuestionRepo};
use crate::services::lock;
use crate::{AppEvent, AppResult, Deps};
use std::sync::{Arc, Mutex, Weak};

/// Turns application events into [`Notice`]s and hands them to every channel.
pub struct NotifyService {
    source: Source,
    prefs: Arc<dyn NotifyPrefsStore>,
    kinds: Mutex<EnabledKinds>,
    channels: Vec<Arc<dyn NotifyChannel>>,
    throttle: Throttle,
}

impl NotifyService {
    /// Loads the stored switches and starts the background event loop when a runtime is present.
    ///
    /// # Errors
    /// Returns storage failures from the prefs store.
    pub async fn load(
        deps: Deps,
        questions: Arc<dyn QuestionRepo>,
        autonomy: Arc<dyn AutonomyRepo>,
        prefs: Arc<dyn NotifyPrefsStore>,
        channels: Vec<Arc<dyn NotifyChannel>>,
    ) -> AppResult<Arc<Self>> {
        let kinds = prefs.load().await?.unwrap_or_else(EnabledKinds::defaults);
        let service = Arc::new(Self {
            source: Source {
                deps,
                questions,
                autonomy,
            },
            prefs,
            kinds: Mutex::new(kinds),
            channels,
            throttle: Throttle::default(),
        });
        spawn_listener(&service);
        Ok(service)
    }

    /// [`Self::load`] with the in-process event channel as the only channel.
    ///
    /// # Errors
    /// Returns storage failures from the prefs store.
    pub async fn load_with_events(
        deps: Deps,
        questions: Arc<dyn QuestionRepo>,
        autonomy: Arc<dyn AutonomyRepo>,
        prefs: Arc<dyn NotifyPrefsStore>,
    ) -> AppResult<Arc<Self>> {
        let events = EventChannel::new(Arc::clone(&deps.bus));
        Self::load(deps, questions, autonomy, prefs, vec![events]).await
    }

    /// Every event kind with its switch.
    #[must_use]
    pub fn event_switches(&self) -> Vec<(NoticeKind, bool)> {
        lock(&self.kinds).entries()
    }

    /// Persists one switch, then returns all switches.
    ///
    /// # Errors
    /// Returns storage failures; the in-memory switch is unchanged on failure.
    pub async fn set_event_switch(
        &self,
        kind: NoticeKind,
        on: bool,
    ) -> AppResult<Vec<(NoticeKind, bool)>> {
        let mut next = lock(&self.kinds).clone();
        next.set(kind, on);
        self.prefs.save(&next).await?;
        *lock(&self.kinds) = next.clone();
        Ok(next.entries())
    }

    /// Handles one event as the background loop does; returns the notice that went out.
    pub async fn raise(&self, event: &AppEvent) -> Option<Notice> {
        let draft = self.source.draft(event).await?;
        if !lock(&self.kinds).is_on(draft.kind) {
            return None;
        }
        let now = self.source.deps.clock.now();
        let Admit::Send { folded } = self
            .throttle
            .admit(now, draft.kind, &draft.item, draft.agent)
        else {
            return None;
        };
        let notice = self.notice(draft, folded);
        for channel in &self.channels {
            if let Err(err) = channel.deliver(&notice).await {
                tracing::warn!(%err, kind = notice.kind.name(), "notice delivery failed");
            }
        }
        Some(notice)
    }

    fn notice(&self, draft: Draft, folded: u32) -> Notice {
        let body = if folded > 0 {
            cap(&format!("{} (+{folded} more)", draft.body))
        } else {
            draft.body
        };
        Notice {
            id: self.source.deps.ids.next_uuid().to_string(),
            kind: draft.kind,
            project: draft.project,
            agent: draft.agent,
            task: draft.task,
            question: draft.question,
            title: draft.title,
            body,
        }
    }
}

fn spawn_listener(service: &Arc<NotifyService>) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    let weak = Arc::downgrade(service);
    let bus = Arc::clone(&service.source.deps.bus);
    runtime.spawn(listen(weak, bus));
}

async fn listen(weak: Weak<NotifyService>, bus: Arc<dyn crate::EventBus>) {
    let mut stream = bus.subscribe();
    while let Some(event) = stream.next().await {
        let Some(service) = weak.upgrade() else {
            return;
        };
        service.raise(&event).await;
    }
}
