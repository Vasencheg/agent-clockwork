//! What a line for the shell would do with git.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::path::Path;

use cwk_adapters::git_line::{git_actions, merges, subcommands};
use cwk_adapters::shell::programs;
use cwk_domain::git_action::GitAction;
use cwk_domain::merge::Merge;
use cwk_domain::names::BranchName;

/// Return whether the only merge in a line may change `main`. The line starts in a
/// folder on `feat/a`, and `../main` is on `main`.
fn may_reach_main(line: &str) -> bool {
    let branch_in = |folder: &Path| {
        let name = if folder == Path::new("../main") { "main" } else { "feat/a" };
        BranchName::new(name).ok()
    };
    let [merge]: [Merge; 1] = merges(line, ".", branch_in).try_into().unwrap();
    merge.may_reach(&BranchName::new("main").unwrap())
}

#[test]
fn a_program_is_found_wherever_it_stands() {
    let lines = [
        "git push",
        "cd x && /usr/bin/git -C y push",
        "sudo -u ann timeout 5s git push",
        "A=1 env B=2 git push",
        "echo \"$(git push)\"",
        "echo `git push`",
        "make 2>&1 | tee log; if true; then git push; fi",
        "cat <<END\ntext\nEND\ngit push",
        "git \\\npush",
        "echo a#b; git push",
        "cat <<<END\ngit push\nEND",
        "echo \"<<X\"\ngit push\nX",
        "until git push; do sleep 1; done",
        "if false; then ls; elif git push; then ls; fi",
        "coproc git push",
        "builtin command git push",
        "stdbuf -o L git push",
        "eval 'git push'",
        "eval git push",
        "bash -lc 'cd x && git push'",
        "git -c alias.p=push p",
        "git -c 'alias.p=!git push origin' p",
        "git -c Alias.P=push p",
        "git -c 'alias.p=! /usr/bin/git -C . push' p",
        "git -c 'alias.p=!sh -c \"git push\"' p",
        "/usr/lib/git-core/git-push origin",
        "sh -c -- 'git push'",
        "bash -c -e 'git push'",
        "bash -c 'echo $(git push)'",
        "eval -- git push",
        "env -S 'git push'",
        "git $'push'",
        "echo $'don\\'t'; git push",
        "bash <<'END'\ncd x\ngit push\nEND",
        "cd x && sh -s <<END\ngit push\nEND\n",
    ];
    for line in lines {
        assert_eq!(git_actions(line), [GitAction::Push], "{line}");
    }
}

#[test]
fn what_is_only_text_is_no_command() {
    let lines = [
        "echo 'git push'",
        "echo '$(git push)'",
        "ls # git push",
        "cat <<'END'\ngit push\nEND\n",
        "grep push git",
        "echo \"; git push\"",
        "git commit-tree -m \"$(cat <<'END'\ndon't\ngit push\nEND\n)\" x",
        "bash run.sh 'git push'",
        "bash run.sh -c 'git push'",
        "bash run.sh <<END\ngit push\nEND",
        "echo \"\\$(git push)\"",
        "echo \"\\`git push\\`\"",
        "echo $'\\'; git push'",
        "cat <<'END-1'\ngit push\nEND-1",
        "cat <<\\END.md\ngit push\nEND.md",
        "cat <<'---'\ngit push\n---",
        "git push --help",
        "git push origin --dry-run",
        "git stash -h",
    ];
    for line in lines {
        assert_eq!(git_actions(line), [], "{line}");
    }
    // The shell looks for the whole name after `<<`.
    assert_eq!(programs("cat <<END2\nEND\nls\nEND2\npwd"), ["cat", "pwd"]);
}

#[test]
fn only_some_uses_of_git_need_permission() {
    let of = |line| git_actions(line).first().copied();
    assert_eq!(of("git stash"), Some(GitAction::Stash));
    assert_eq!(of("git stash list"), None);
    assert_eq!(of("git checkout main"), None);
    assert_eq!(of("git checkout -B main"), Some(GitAction::Reset));
    assert_eq!(of("git checkout -Bmain"), Some(GitAction::Reset));
    assert_eq!(of("git switch -qCmain"), Some(GitAction::Reset));
    assert_eq!(of("git checkout -bBig"), None);
    assert_eq!(of("git branch -df x"), Some(GitAction::ForceDeleteBranch));
    assert_eq!(of("git branch new"), None);
    assert_eq!(of("git branch -f main x"), Some(GitAction::Reset));
    assert_eq!(of("git branch -d x"), Some(GitAction::DeleteBranch));
    assert_eq!(of("git branch -d -f x"), Some(GitAction::ForceDeleteBranch));
    assert_eq!(subcommands("git -c a=b log | git --version"), ["log", ""]);
}

#[test]
fn a_merge_goes_into_the_branch_of_its_folder() {
    assert!(!may_reach_main("git merge feat/b"));
    assert!(may_reach_main("git -C ../main merge feat/a"));
    assert!(may_reach_main("cd ../main && git merge feat/a"));
    assert!(may_reach_main("git switch main && git merge feat/a"));
    assert!(!may_reach_main("git switch -c new && git merge feat/a"));
    assert!(may_reach_main("git rebase feat/a main"));
    assert!(may_reach_main("git checkout -Bmain && git merge feat/a"));
    assert!(may_reach_main("cd ../main && bash -c 'cd ../x' && git merge feat/a"));
}

#[test]
fn in_doubt_a_merge_can_go_anywhere() {
    assert!(may_reach_main("cd $FOLDER && git merge feat/a"));
    assert!(may_reach_main("GIT_DIR=x git merge feat/a"));
    // The first switch may fail, or both hold.
    assert!(may_reach_main("git switch main; git switch feat/b; git merge x"));
    assert!(!may_reach_main("git switch main && git switch feat/b && git merge x"));
    // What was done in brackets does not hold after them.
    assert!(may_reach_main("cd ../main && (cd ../x && git log) && git merge feat/a"));
}

#[test]
fn a_merge_that_is_finished_or_undone_is_none() {
    let lines = ["git merge --abort", "git rebase --continue", "git log"];
    assert!(lines.iter().all(|line| merges(line, ".", |_| None).is_empty()));
}
