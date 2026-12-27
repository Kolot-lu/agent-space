//! Device resource view UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, DeviceProfile, Outcome};

impl Handler {
    pub(super) fn get_resources(&self) -> Outcome {
        resources_ok(&self.governor.view())
    }

    pub(super) async fn set_device_profile(&self, profile: Option<DeviceProfile>) -> Outcome {
        match self
            .governor
            .set_profile(mapping::device_profile_in(profile))
            .await
        {
            Ok(view) => resources_ok(&view),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn set_fast_indexing(&self, enabled: bool) -> Outcome {
        match self.governor.set_fast_indexing(enabled).await {
            Ok(view) => resources_ok(&view),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn set_light_lane(&self, enabled: bool) -> Outcome {
        match self.governor.set_light_lane(enabled).await {
            Ok(view) => resources_ok(&view),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn use_automatic_limits(&self) -> Outcome {
        match self.commands.use_automatic_limits().await {
            Ok(()) => resources_ok(&self.governor.view()),
            Err(err) => failure(err),
        }
    }
}

fn resources_ok(view: &kas_app::ResourceView) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Resources {
            view: mapping::resource_view(view),
        },
    }
}
