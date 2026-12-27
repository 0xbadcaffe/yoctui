use super::*;

#[test]
fn overview_views_cycle_and_select_by_number() {
    assert_eq!(OverviewView::Timeline.shifted(-1), OverviewView::BuildStats);
    assert_eq!(
        OverviewView::from_number(7),
        Some(OverviewView::SupplyChain)
    );
    assert_eq!(OverviewView::from_number(9), Some(OverviewView::BuildStats));
}

#[test]
fn buildstats_rankings_keep_zero_measurements_and_exclude_unknowns() {
    let row = |recipe: &str, started_ms, elapsed_ms, peak_kib, io_bytes| TaskCost {
        recipe: recipe.into(),
        task: "do_compile".into(),
        started_ms,
        elapsed_ms,
        peak_kib,
        io_bytes,
        status: "PASSED".into(),
    };
    let mut state = BuildStatsState::default();
    state.install(Ok(BuildStatsReport {
        runs: vec!["new".into(), "old".into()],
        tasks: vec![
            row("first", Some(25), 90, None, Some(7)),
            row("second", Some(1), 100, Some(0), None),
            row("third", None, 5, Some(80), Some(1)),
        ],
        ..Default::default()
    }));
    assert_eq!(&*state.order, &[1, 0, 2]);
    assert_eq!(&*state.timeline, &[1, 0]);
    assert_eq!(state.end_ms, 115);
    state.apply(BuildStatsAction::Sort);
    assert_eq!(&*state.order, &[2, 1]);
    state.apply(BuildStatsAction::Move(isize::MAX));
    assert_eq!(state.selection, 1);
    state.apply(BuildStatsAction::Sort);
    assert_eq!(state.selection, 0);
    assert_eq!(&*state.order, &[0, 2]);
    state.apply(BuildStatsAction::Run(1));
    assert_eq!(state.requested.as_deref(), Some("old"));
    state.apply(BuildStatsAction::Refresh);
    assert_eq!(state.requested, None);
    state.install(Err("stats removed".into()));
    assert!(state.report.is_none() && state.order.is_empty() && state.timeline.is_empty());
}
