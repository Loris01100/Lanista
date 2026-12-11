---
name: pr
description: Push the current feature branch, open its pull request into develop and turn on auto-merge, so it merges by itself once CI is green.
disable-model-invocation: true
---

# Open the pull request into develop

The developer commits; this skill never commits, amends, rebases or force-pushes.

1. `git status --porcelain` and `git branch --show-current`.
   - Stop if the branch is `develop` or `main`: work happens on a feature branch.
   - Stop if the working tree has uncommitted changes: tell the developer to commit first, with the proposed commit message if this session made the changes.
2. `git fetch origin develop`, then `git log --oneline origin/develop..HEAD`. Stop if there is no commit ahead of `origin/develop`.
3. `git push -u origin HEAD`.
4. `gh pr list --head <branch> --state open --json number,url`. If a pull request is already open, skip to step 6 with it.
5. Open it: `gh pr create --base develop --title "<title>" --body-file <file>` (write the body to a file in the scratchpad).
   - Title: the branch's main commit summary, in the commit convention (`feat : …`, `fix : …`, `chore : …`, `docs : …`, `test : …`); with several commits, one line that covers them.
   - Body, in English, short, filled in from [.github/pull_request_template.md](../../../.github/pull_request_template.md) and keeping its headings: under « What changes », a few bullets drawn from the commits and the diff (`git diff origin/develop...HEAD --stat`); under « Checks », tick what holds for the branch; then one `Closes #N` line per issue the commits or the branch refer to (look for `#N` in the commit messages; ask if none is found and the work clearly comes from an issue), or no such line if there is none. End with the pull request attribution line from the system reminder, if there is one.
6. `gh pr merge <number> --auto --merge`. It merges by itself once CI is green; `main` is never targeted here.
7. Reply with the pull request's URL and that auto-merge is on. Do not wait for CI.
