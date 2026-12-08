//! Repository trust: git does not run in a repository whose configuration
//! names programs until the policy trusts it with exactly those programs.
//!
//! The policy is process-wide and set once, so every test here shares one,
//! keyed by repository: each test works in its own temporary repository.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use knot_git::trust::repository_programs;
use knot_git::{GitError, Repository, RepositoryPrograms, Runner, TrustPolicy, configure_trust};

static TRUSTED: Mutex<Vec<RepositoryPrograms>> = Mutex::new(Vec::new());
static REFUSED: Mutex<Vec<RepositoryPrograms>> = Mutex::new(Vec::new());

struct Recorded;

impl TrustPolicy for Recorded {
    fn is_trusted(&self, programs: &RepositoryPrograms) -> bool {
        TRUSTED.lock().unwrap().contains(programs)
    }

    fn refused(&self, programs: &RepositoryPrograms) {
        REFUSED.lock().unwrap().push(programs.clone());
    }
}

fn install_policy() {
    // Every test calls this; only the first one sets it.
    configure_trust(Box::new(Recorded));
}

fn refusals_for(repository: &Path) -> usize {
    let repository = fs::canonicalize(repository).unwrap();
    REFUSED.lock()
           .unwrap()
           .iter()
           .filter(|programs| programs.repository == repository)
           .count()
}

fn trust(folder: &Path) {
    let programs = repository_programs(folder).unwrap().expect("a repository");
    TRUSTED.lock().unwrap().push(programs);
}

/// A repository with `f.txt` committed and changed since, whose
/// `.gitattributes` routes it through filter `x` - not yet configured. The
/// second folder is outside it, for markers.
fn repository() -> (tempfile::TempDir, tempfile::TempDir) {
    install_policy();
    let dir = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Runner::new(dir.path()).run(args).unwrap();
    };
    run(&["init", "-q", "-b", "main"]);
    run(&["config", "user.email", "test@example.com"]);
    run(&["config", "user.name", "Test"]);
    run(&["config", "commit.gpgsign", "false"]);
    fs::write(dir.path().join(".gitattributes"), "f.txt filter=x\n").unwrap();
    fs::write(dir.path().join("f.txt"), "one\n").unwrap();
    run(&["add", "."]);
    run(&["commit", "-qm", "root"]);
    fs::write(dir.path().join("f.txt"), "two\n").unwrap();
    (dir, tools)
}

/// Configures filter `x`'s `clean` to create `marker` and pass the content
/// through - set by the test, through git, while nothing is configured yet.
fn configure_clean_filter(dir: &Path, marker: &Path) {
    Runner::new(dir).run(&["config",
                           "filter.x.clean",
                           &format!("touch '{}'; cat", marker.display())])
                    .unwrap();
}

fn marker(tools: &tempfile::TempDir) -> PathBuf {
    tools.path().join("clean-ran")
}

#[test]
fn an_untrusted_clean_filter_does_not_run_and_the_refusal_is_reported() {
    let (dir, tools) = repository();
    let ran = marker(&tools);
    configure_clean_filter(dir.path(), &ran);

    let error = Repository::open(dir.path()).stage(&["f.txt"]).unwrap_err();

    assert!(matches!(error, GitError::Untrusted { .. }), "{error}");
    assert!(!ran.exists(), "the clean filter ran");
    assert!(refusals_for(dir.path()) > 0);
}

#[test]
fn a_trusted_clean_filter_runs() {
    let (dir, tools) = repository();
    let ran = marker(&tools);
    configure_clean_filter(dir.path(), &ran);

    trust(dir.path());
    Repository::open(dir.path()).stage(&["f.txt"]).unwrap();

    assert!(ran.exists(), "the clean filter ran once trusted");
}

/// Trust covers the programs it was given: one added afterwards - here
/// straight into `.git/config`, as a pulled include or another tool might -
/// is asked about again.
#[test]
fn a_program_added_after_trust_is_refused_until_trusted_again() {
    let (dir, tools) = repository();
    let ran = marker(&tools);
    configure_clean_filter(dir.path(), &ran);
    trust(dir.path());
    let config = dir.path().join(".git/config");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("[merge \"x\"]\n\tdriver = cat %A\n");
    fs::write(&config, text).unwrap();

    let error = Repository::open(dir.path()).stage(&["f.txt"]).unwrap_err();

    assert!(matches!(error, GitError::Untrusted { .. }), "{error}");
    assert!(!ran.exists(), "the clean filter ran");
}

/// A hook defined in configuration runs even with `core.hooksPath` set to
/// `/dev/null`, so it counts as a program too.
#[test]
fn a_hook_defined_in_configuration_is_refused() {
    let (dir, tools) = repository();
    let ran = tools.path().join("hook-ran");
    let run = |args: &[&str]| {
        Runner::new(dir.path()).run(args).unwrap();
    };
    run(&["config", "hook.mark.event", "post-index-change"]);
    run(&["config",
          "hook.mark.command",
          &format!("touch '{}'", ran.display())]);

    let error = Repository::open(dir.path()).status().unwrap_err();

    assert!(matches!(error, GitError::Untrusted { .. }), "{error}");
    assert!(!ran.exists(), "the configured hook ran");
}

/// Included files are the repository's configuration too.
#[test]
fn a_filter_in_an_included_file_is_refused() {
    let (dir, tools) = repository();
    let ran = marker(&tools);
    fs::write(dir.path().join("extra.cfg"),
              format!("[filter \"x\"]\n\tclean = touch '{}'; cat\n", ran.display())).unwrap();
    Runner::new(dir.path()).run(&["config", "include.path", "../extra.cfg"])
                           .unwrap();

    let error = Repository::open(dir.path()).stage(&["f.txt"]).unwrap_err();

    assert!(matches!(error, GitError::Untrusted { .. }), "{error}");
    assert!(!ran.exists(), "the included clean filter ran");
}

#[test]
fn a_repository_that_names_no_programs_is_not_checked_by_the_policy() {
    let (dir, _tools) = repository();
    // Filter `x` is named in `.gitattributes` but configured nowhere.
    let programs = repository_programs(dir.path()).unwrap()
                                                  .expect("a repository");

    Repository::open(dir.path()).stage(&["f.txt"]).unwrap();

    assert!(programs.settings.is_empty(), "{:?}", programs.settings);
    assert_eq!(refusals_for(dir.path()), 0);
}

#[test]
fn a_folder_outside_any_repository_has_no_repository_programs() {
    install_policy();
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(repository_programs(dir.path()).unwrap(), None);
}

/// `app`, a repository with `vendor/library` checked out as a submodule
/// whose `f.txt` goes through filter `x` and is changed since its commit.
/// Returns the submodule's checkout. Nothing configures filter `x` yet.
fn app_with_submodule(dir: &Path) -> PathBuf {
    install_policy();
    let git = |folder: &Path, args: &[&str]| {
        Runner::new(folder).run(args).unwrap();
    };
    let init = |folder: &Path| {
        fs::create_dir_all(folder).unwrap();
        git(folder, &["init", "-q", "-b", "main"]);
        git(folder, &["config", "user.email", "test@example.com"]);
        git(folder, &["config", "user.name", "Test"]);
        git(folder, &["config", "commit.gpgsign", "false"]);
    };
    let (library, app) = (dir.join("library"), dir.join("app"));
    init(&library);
    fs::write(library.join(".gitattributes"), "f.txt filter=x\n").unwrap();
    fs::write(library.join("f.txt"), "one\n").unwrap();
    git(&library, &["add", "."]);
    git(&library, &["commit", "-qm", "root"]);
    init(&app);
    fs::write(app.join("main.txt"), "main\n").unwrap();
    git(&app, &["add", "."]);
    git(&app, &["commit", "-qm", "root"]);
    git(&app,
        &["-c",
          "protocol.file.allow=always",
          "submodule",
          "add",
          "-q",
          library.to_str().unwrap(),
          "vendor/library"]);
    git(&app, &["commit", "-qm", "add submodule"]);
    let checkout = app.join("vendor/library");
    // Same size, new content: git has to read the file to compare it.
    fs::write(checkout.join("f.txt"), "two\n").unwrap();
    checkout
}

/// A submodule's configuration lives in its own git folder, outside the
/// repository's `local` scope, yet the repository's `status` runs git in
/// the submodule: its clean filter is the repository's to answer for.
#[test]
fn a_submodules_clean_filter_does_not_run_until_trusted() {
    let dir = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let ran = marker(&tools);
    let checkout = app_with_submodule(dir.path());
    let app = dir.path().join("app");
    configure_clean_filter(&checkout, &ran);

    let error = Repository::open(&app).status().unwrap_err();

    assert!(matches!(error, GitError::Untrusted { .. }), "{error}");
    assert!(!ran.exists(), "the submodule's clean filter ran");
    let programs = repository_programs(&app).unwrap().expect("a repository");
    assert_eq!(programs.settings[0].submodule.as_deref(),
               Some("vendor/library"));

    trust(&app);
    Repository::open(&app).status().unwrap();

    assert!(ran.exists(), "once trusted, the submodule's filter runs");
}

/// `status` enters a populated gitlink whether `.gitmodules` names it or
/// not, so one the index alone knows about is read too.
#[test]
fn a_submodule_missing_from_gitmodules_is_still_checked() {
    let dir = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let ran = marker(&tools);
    let checkout = app_with_submodule(dir.path());
    let app = dir.path().join("app");
    Runner::new(&app).run(&["rm", "-q", "--cached", ".gitmodules"])
                     .unwrap();
    fs::remove_file(app.join(".gitmodules")).unwrap();
    Runner::new(&app).run(&["commit", "-qm", "drop .gitmodules"])
                     .unwrap();
    configure_clean_filter(&checkout, &ran);

    let error = Repository::open(&app).status().unwrap_err();

    assert!(matches!(error, GitError::Untrusted { .. }), "{error}");
    assert!(!ran.exists(), "the unlisted submodule's clean filter ran");
}

/// A hooks folder (husky, say) is turned off on every call Knot makes on
/// its own, so it alone asks nothing - and its hooks still do not run.
#[test]
fn a_repository_whose_only_program_is_a_hooks_folder_is_not_asked_about() {
    let (dir, tools) = repository();
    let ran = tools.path().join("husky-ran");
    let hooks = dir.path().join(".husky");
    fs::create_dir_all(&hooks).unwrap();
    let hook = hooks.join("post-index-change");
    fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", ran.display())).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    Runner::new(dir.path()).run(&["config", "core.hooksPath", ".husky"])
                           .unwrap();

    Repository::open(dir.path()).stage(&["f.txt"]).unwrap();

    assert_eq!(refusals_for(dir.path()), 0);
    assert!(!ran.exists(),
            "the hooks folder is still off for Knot's calls");
}

/// A textconv is turned off on the diffs Knot reads, so it alone asks
/// nothing - and the diff is read without running it.
#[test]
fn a_repository_whose_only_program_is_a_textconv_is_not_asked_about() {
    let (dir, tools) = repository();
    let ran = tools.path().join("textconv-ran");
    fs::write(dir.path().join(".gitattributes"), "f.txt diff=x\n").unwrap();
    Runner::new(dir.path()).run(&["config",
                                  "diff.x.textconv",
                                  &format!("sh -c 'touch {}; cat \"$1\"' -", ran.display())])
                           .unwrap();

    let diff = Repository::open(dir.path()).file_diff("f.txt", None, false);

    assert!(diff.is_ok(), "{diff:?}");
    assert_eq!(refusals_for(dir.path()), 0);
    assert!(!ran.exists(), "the textconv ran");
}

/// A worktree checked while it named no programs, whose `.git` is then
/// rewritten to point at another repository that does: the next call reads
/// the new repository rather than the cached answer, and its filter does not
/// run. Nothing the first answer was read from changes - only the pointer.
#[test]
fn a_worktree_whose_git_file_is_swapped_is_read_again() {
    let (dir, tools) = repository();
    let worktree = tools.path().join("feature");
    Runner::new(dir.path()).run(&["worktree", "add", "-q", worktree.to_str().unwrap()])
                           .unwrap();
    fs::write(worktree.join("f.txt"), "changed\n").unwrap();
    let before = repository_programs(&worktree).unwrap()
                                               .expect("a repository");
    assert!(before.settings.is_empty(), "{:?}", before.settings);

    let (other, _other_tools) = repository();
    let ran = marker(&tools);
    configure_clean_filter(other.path(), &ran);
    fs::write(worktree.join(".git"),
              format!("gitdir: {}\n", other.path().join(".git").display())).unwrap();

    let after = repository_programs(&worktree).unwrap()
                                              .expect("a repository");
    assert!(!after.settings.is_empty(),
            "the swapped repository's filter was missed");
    let error = Repository::open(&worktree).stage(&["f.txt"]).unwrap_err();
    assert!(matches!(error, GitError::Untrusted { .. }), "{error}");
    assert!(!ran.exists(), "the clean filter ran");
}

/// A folder git cannot open although it holds a `.git` is not taken for "no
/// repository", which git would be allowed to run in: the check fails, and
/// so does the call it guards.
#[test]
fn a_repository_git_cannot_resolve_fails_closed() {
    install_policy();
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(".git"),
              "gitdir: /nonexistent/knot-trust-test\n").unwrap();

    assert!(repository_programs(dir.path()).is_err());
    assert!(Repository::open(dir.path()).status().is_err());
}

/// A gitfile rewritten in place to point at another repository, at the same
/// length and with its modification time put back (`touch -r`): the folder
/// is resolved again rather than answered from before, because the stamp
/// holds the status-change time, which cannot be put back.
#[test]
fn a_git_file_rewritten_with_its_time_put_back_is_resolved_again() {
    let (dir, tools) = repository();
    let worktree = tools.path().join("feature");
    Runner::new(dir.path()).run(&["worktree", "add", "-q", worktree.to_str().unwrap()])
                           .unwrap();
    fs::write(worktree.join("f.txt"), "changed\n").unwrap();
    let gitfile = worktree.join(".git");
    let original = fs::read_to_string(&gitfile).unwrap();
    let before = repository_programs(&worktree).unwrap()
                                               .expect("a repository");
    assert!(before.settings.is_empty(), "{:?}", before.settings);

    let (other, _other_tools) = repository();
    let ran = marker(&tools);
    configure_clean_filter(other.path(), &ran);
    let target = other.path().join(".git").display().to_string();
    let swapped = same_length(&original, &target);
    let modified = fs::metadata(&gitfile).unwrap().modified().unwrap();
    fs::write(&gitfile, &swapped).unwrap();
    fs::File::options().write(true)
                       .open(&gitfile)
                       .unwrap()
                       .set_modified(modified)
                       .unwrap();
    assert_eq!(fs::metadata(&gitfile).unwrap().len(), original.len() as u64);
    assert_eq!(fs::metadata(&gitfile).unwrap().modified().unwrap(),
               modified);

    let error = Repository::open(&worktree).stage(&["f.txt"]).unwrap_err();
    assert!(matches!(error, GitError::Untrusted { .. }), "{error}");
    assert!(!ran.exists(), "the clean filter ran");
}

/// `gitdir: <target>` padded to `original`'s length with doubled slashes,
/// which name the same path.
fn same_length(original: &str, target: &str) -> String {
    let bare = format!("gitdir: {target}\n");
    assert!(bare.len() <= original.len(),
            "the swapped path must not be longer than the original");
    let padding = "/".repeat(original.len() - bare.len());
    format!("gitdir: {padding}{target}\n")
}

/// A `.git` that appears between a folder and the repository it was
/// resolved to changes where the folder leads, and is read.
#[test]
fn a_git_file_appearing_above_a_folder_is_read() {
    let (dir, tools) = repository();
    let folder = dir.path().join("sub").join("deeper");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("g.txt"), "g\n").unwrap();
    let before = repository_programs(&folder).unwrap().expect("a repository");
    assert!(before.settings.is_empty(), "{:?}", before.settings);

    let (other, _other_tools) = repository();
    configure_clean_filter(other.path(), &marker(&tools));
    fs::write(dir.path().join("sub").join(".git"),
              format!("gitdir: {}\n", other.path().join(".git").display())).unwrap();

    let after = repository_programs(&folder).unwrap().expect("a repository");
    assert!(!after.settings.is_empty(), "the new .git was missed");
}

/// A linked worktree redirected through its `commondir` pointer file to
/// another repository: what it is checked against from then on is that
/// repository, so a program added there afterwards is seen. Were the pointer
/// files not stamped, the folder would keep resolving to the repository it
/// led to before, and the new repository's configuration would go unwatched.
#[test]
fn a_worktree_redirected_through_its_commondir_is_watched_there() {
    let (dir, tools) = repository();
    let worktree = tools.path().join("feature");
    Runner::new(dir.path()).run(&["worktree", "add", "-q", worktree.to_str().unwrap()])
                           .unwrap();
    let before = repository_programs(&worktree).unwrap()
                                               .expect("a repository");
    assert!(before.settings.is_empty(), "{:?}", before.settings);

    // A repository with no configuration file yet: nothing git reports
    // reading names it, so only the resolved directories say to watch it.
    let (other, _other_tools) = repository();
    let other_config = other.path().join(".git/config");
    fs::remove_file(&other_config).unwrap();
    let commondir = dir.path().join(".git/worktrees/feature/commondir");
    assert!(commondir.is_file(),
            "git keeps a commondir for the worktree");
    fs::write(&commondir,
              format!("{}\n", other.path().join(".git").display())).unwrap();
    let redirected = repository_programs(&worktree).unwrap()
                                                   .expect("a repository");
    assert!(redirected.settings.is_empty(), "{:?}", redirected.settings);

    fs::write(&other_config,
              format!("[filter \"x\"]\n\tclean = touch '{}'; cat\n",
                      marker(&tools).display())).unwrap();

    let after = repository_programs(&worktree).unwrap()
                                              .expect("a repository");
    assert!(!after.settings.is_empty(),
            "a program added to the repository the commondir names was missed");
}

/// A folder reached through a link with no `.git` of its own: when the link
/// is pointed into another repository, the folder is resolved again as that
/// repository, though no `.git` on the link's own path changed.
#[test]
fn a_folder_reached_through_a_repointed_link_is_read_again() {
    let (repo_a, tools) = repository();
    let (repo_b, _b_tools) = repository();
    configure_clean_filter(repo_b.path(), &marker(&tools));
    for repo in [repo_a.path(), repo_b.path()] {
        fs::create_dir(repo.join("x")).unwrap();
    }
    let link = tools.path().join("link");
    std::os::unix::fs::symlink(repo_a.path().join("x"), &link).unwrap();
    let before = repository_programs(&link).unwrap().expect("a repository");
    assert!(before.settings.is_empty(), "{:?}", before.settings);

    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(repo_b.path().join("x"), &link).unwrap();

    let after = repository_programs(&link).unwrap().expect("a repository");
    assert!(!after.settings.is_empty(),
            "the repository the link now leads into was missed");
}
