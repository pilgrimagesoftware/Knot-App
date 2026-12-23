//! Scheduled starts and idle shutdown: tick intervals and the countdown window.

use std::time::Duration;

/// How often the scheduled-start ticker checks every scheduled agent (#404).
/// Runs are minute-granular and the grace window is ten minutes, so thirty
/// seconds starts a run within half a minute of its time without busying the
/// main thread.
pub(crate) const SCHEDULE_TICK_INTERVAL: Duration = Duration::from_secs(30);

/// How often a workspace window checks its agents for idling (#404). Idle
/// periods are minutes long; checking every frame would only spend the main
/// thread.
pub(crate) const IDLE_CHECK_INTERVAL: Duration = Duration::from_secs(15);

/// How often background processes are sampled for idle tracking alone, when
/// no processes section is open (#404). Open, the section's own interval
/// applies.
pub(crate) const IDLE_PROCESS_SAMPLE_INTERVAL: Duration = Duration::from_secs(60);

/// How close to an idle shutdown the countdown appears: the smaller of this
/// and half the idle period (#404, `agent-list-ui`).
pub(crate) const IDLE_COUNTDOWN_WINDOW: Duration = Duration::from_secs(10 * 60);

/// How much more wall-clock time than monotonic time may pass between two
/// scheduled-start ticks before Knot concludes the computer slept in between
/// (#621). Clock slewing and a slow main thread move both clocks alike; a
/// minute is far above that and far below any sleep that could miss a run.
pub(crate) const SLEEP_DETECTION_SLACK: Duration = Duration::from_secs(60);

/// Whether `std::time::Instant` stops while the computer sleeps, which is
/// what lets [`SLEEP_DETECTION_SLACK`] tell a sleep from a stalled timer
/// (#621). On macOS it reads `CLOCK_UPTIME_RAW` and on Linux
/// `CLOCK_MONOTONIC`, neither of which counts sleep. Elsewhere that is not
/// documented, so every run more than the grace period late stays missed.
pub(crate) const MONOTONIC_EXCLUDES_SLEEP: bool =
    cfg!(any(target_os = "macos", target_os = "linux"));
