---
name: release
description: Open (or update) the pull request from develop into main, listing the pull requests merged into develop since main last moved. Never merges.
disable-model-invocation: true
---

# Open the release pull request, develop into main

This skill opens the pull request and stops. Never run `gh pr merge` on it, never turn on auto-merge, never tag nor push to `main`: the developer reviews and merges it. A phase tag (`phase-N`) is set only on an explicit request, after the merge.

1. `git fetch origin main develop`. Stop if `git log --oneline origin/main..origin/develop` is empty: nothing to release.
2. Generate this release's changelog: `uvx git-cliff origin/main..origin/develop --strip all > <scratchpad>/changes.md`. Check that each of its `- ` lines is in `git show origin/develop:CHANGELOG.md`. If one is missing, go on, but say in the reply that `CHANGELOG.md` is stale on develop and should be regenerated (`uvx git-cliff -o CHANGELOG.md`) in a `docs` pull request before merging the release. Never commit it from this skill.
3. List the pull requests merged into develop since main last moved: `git log --first-parent --format='%s' origin/main..origin/develop` and keep the `Merge pull request #N from …` lines. For each N: `gh pr view N --json number,title`.
   - Commits pushed straight to develop (not merges) go in their own short list, with their summary.
4. Body, in English, written to a file in the scratchpad:
   - `## Pull requests`: one line per pull request, `- #N title`.
   - `## Other commits`: only if step 3 found some.
   - `## Changelog`: `changes.md` from step 2 without its `## En cours` heading, the base for Steam's update notes.
   - No `Closes #N` lines: `.github/workflows/issues.yml` already closed those issues when each pull request merged into develop.
   - The pull request attribution line from the system reminder, if there is one.
5. `gh pr list --base main --head develop --state open --json number,url`.
   - None open: `gh pr create --base main --head develop --title "release : <the main changes in a few words>" --body-file <file>`.
   - One open: update it with `gh pr edit <number> --body-file <file>`.
6. Reply with the URL and the list of pull requests it carries. Do not wait for CI: pull requests into main run every job to the end, Windows included, which is where determinism breaks show up.
