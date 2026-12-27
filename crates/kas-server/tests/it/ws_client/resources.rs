//! `/ui` resource view commands.

use super::*;
use kas_protocol::{DeviceProfile, LimitsMode, ProfileSource};

#[tokio::test]
async fn get_resources_set_profile_and_use_automatic_limits() {
    let (mut ws, _harness) = connect_welcomed("secret").await;

    send_request(&mut ws, RequestId(2), Command::GetResources).await;
    let Outcome::Success {
        output: CommandOutput::Resources { view },
    } = expect_success(&mut ws, RequestId(2)).await
    else {
        panic!("expected Resources");
    };
    assert_eq!(view.limits_mode, LimitsMode::Manual);
    assert_eq!(view.auto_limits.heavy_cap, view.budget.heavy_cap);

    send_request(
        &mut ws,
        RequestId(3),
        Command::SetDeviceProfile {
            profile: Some(DeviceProfile::Dedicated),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Resources { view },
    } = expect_success(&mut ws, RequestId(3)).await
    else {
        panic!("expected Resources");
    };
    assert_eq!(view.budget.profile, DeviceProfile::Dedicated);
    assert_eq!(view.budget.source, ProfileSource::User);

    send_request(
        &mut ws,
        RequestId(4),
        Command::SetDeviceProfile { profile: None },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Resources { view },
    } = expect_success(&mut ws, RequestId(4)).await
    else {
        panic!("expected Resources");
    };
    assert_eq!(view.budget.source, ProfileSource::Detected);
    assert_eq!(view.detected, DeviceProfile::Personal);

    send_request(&mut ws, RequestId(5), Command::UseAutomaticLimits).await;
    let Outcome::Success {
        output: CommandOutput::Resources { view },
    } = expect_success(&mut ws, RequestId(5)).await
    else {
        panic!("expected Resources");
    };
    assert_eq!(view.limits_mode, LimitsMode::Auto);

    assert!(view.fast_indexing);
    send_request(
        &mut ws,
        RequestId(6),
        Command::SetFastIndexing { enabled: false },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Resources { view },
    } = expect_success(&mut ws, RequestId(6)).await
    else {
        panic!("expected Resources");
    };
    assert!(!view.fast_indexing);

    assert_eq!(view.light_lane, Some(true));
    send_request(
        &mut ws,
        RequestId(7),
        Command::SetLightLane { enabled: false },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Resources { view },
    } = expect_success(&mut ws, RequestId(7)).await
    else {
        panic!("expected Resources");
    };
    assert_eq!(view.light_lane, Some(false));
}
