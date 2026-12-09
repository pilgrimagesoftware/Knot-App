//! Unit tests for [`super`].

use super::issue_list_with;
use crate::error::ForgeError;
use crate::repo_slug::RepoSlug;
use crate::runner::stub::StubRunner;

fn slug() -> RepoSlug {
    RepoSlug { owner: "acme".to_owned(),
               repo:  "widget".to_owned(), }
}

fn raw_issue(number: u64) -> String {
    format!(r#"{{"number":{number},"title":"Title {number}","url":"https://github.com/acme/widget/issues/{number}","labels":[{{"name":"bug"}},{{"name":"p1"}}],"author":{{"login":"octocat"}},"createdAt":"2024-01-01T00:00:00Z","updatedAt":"2024-01-{number:02}T00:00:00Z"}}"#)
}

#[test]
fn issue_list_runs_the_expected_argv() {
    let runner = StubRunner::new(|args| {
        assert_eq!(args,
                   ["issue",
                    "list",
                    "--repo",
                    "acme/widget",
                    "--state",
                    "open",
                    "--limit",
                    "11",
                    "--json",
                    "number,title,url,labels,author,createdAt,updatedAt"]);
        Ok("[]".to_owned())
    });

    let page = issue_list_with(&runner, &slug(), 10).unwrap();

    assert!(page.issues.is_empty());
    assert!(!page.truncated);
}

#[test]
fn issue_list_parses_every_field() {
    let runner = StubRunner::ok(&format!("[{}]", raw_issue(1)));

    let page = issue_list_with(&runner, &slug(), 10).unwrap();

    assert_eq!(page.issues.len(), 1);
    let issue = &page.issues[0];
    assert_eq!(issue.number, 1);
    assert_eq!(issue.title, "Title 1");
    assert_eq!(issue.url, "https://github.com/acme/widget/issues/1");
    assert_eq!(issue.labels, vec!["bug".to_owned(), "p1".to_owned()]);
    assert_eq!(issue.author.as_deref(), Some("octocat"));
    assert_eq!(issue.created_at.unix_timestamp(), 1704067200);
    assert!(!page.truncated);
}

#[test]
fn issue_list_reports_truncation_when_the_limit_plus_one_came_back() {
    let issues = (1..=11).map(raw_issue).collect::<Vec<_>>().join(",");
    let runner = StubRunner::ok(&format!("[{issues}]"));

    let page = issue_list_with(&runner, &slug(), 10).unwrap();

    assert_eq!(page.issues.len(), 10);
    assert!(page.truncated);
}

#[test]
fn issue_list_is_not_truncated_at_exactly_the_limit() {
    let issues = (1..=10).map(raw_issue).collect::<Vec<_>>().join(",");
    let runner = StubRunner::ok(&format!("[{issues}]"));

    let page = issue_list_with(&runner, &slug(), 10).unwrap();

    assert_eq!(page.issues.len(), 10);
    assert!(!page.truncated);
}

#[test]
fn issue_list_surfaces_a_failed_run() {
    let runner = StubRunner::failing("HTTP 404: Not Found", 1);

    match issue_list_with(&runner, &slug(), 10) {
        Err(ForgeError::Command { output, code, .. }) => {
            assert!(output.contains("404"));
            assert_eq!(code, 1);
        }
        other => panic!("expected Command, got {other:?}"),
    }
}

#[test]
fn issue_list_surfaces_a_missing_binary() {
    assert!(matches!(issue_list_with(&StubRunner::missing(), &slug(), 10),
                     Err(ForgeError::Missing)));
}

#[test]
fn issue_list_rejects_an_unparseable_timestamp() {
    let bad = r#"[{"number":1,"title":"t","url":"https://github.com/acme/widget/issues/1","labels":[],"author":null,"createdAt":"not-a-date","updatedAt":"2024-01-01T00:00:00Z"}]"#;
    let runner = StubRunner::ok(bad);

    assert!(matches!(issue_list_with(&runner, &slug(), 10),
                     Err(ForgeError::Parse(_))));
}
