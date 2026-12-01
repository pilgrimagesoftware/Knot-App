//! One health-probe cycle, apart from supervision: how many failed probes
//! it takes to call a server unhealthy, and that a good one clears the count.

use super::*;

#[tokio::test]
async fn the_probe_cycle_trips_only_after_consecutive_failures() {
    let addr: SocketAddr = ([127, 0, 0, 1], free_port().await).into();
    let mut failures = ProbeFailures::new(2);
    let mut ticker = interval_at(Instant::now(), StdDuration::from_millis(5));
    let timeout = StdDuration::from_millis(200);

    assert_eq!(probe_cycle(addr, &mut ticker, &mut failures, timeout).await,
               ProbeVerdict::Degraded,
               "one failed probe is tolerated");
    assert_eq!(probe_cycle(addr, &mut ticker, &mut failures, timeout).await,
               ProbeVerdict::Unhealthy,
               "the threshold restarts the server");
}

#[tokio::test]
async fn the_probe_cycle_reports_a_live_server_healthy() {
    let mut server = McpServer::new(0, Arc::new(EmptyCatalog), no_agents());
    server.start().await.expect("server starts");
    let addr = server.bound_addr().expect("bound");
    let mut failures = ProbeFailures::new(2);
    failures.record_failure();
    let mut ticker = interval_at(Instant::now(), StdDuration::from_millis(5));

    let verdict = probe_cycle(addr, &mut ticker, &mut failures, StdDuration::from_secs(2)).await;

    assert_eq!(verdict, ProbeVerdict::Healthy);
    assert_eq!(failures.consecutive(),
               0,
               "a healthy probe clears the count");
    server.stop();
}
