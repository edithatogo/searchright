# Conductor upstream capabilities

Observed upstream version: **0.3.0** on 2026-08-05.

The repository uses the current product, product-guidelines, tech-stack, workflow,
code-styleguide and track artefacts. It is prepared for adaptive host UX, smart
logical reversion and review-fix phases. The installer chooses Gemini CLI,
Antigravity or Claude Code according to the available host.

No documented upstream switch named `experimental` was found in the observed
version. Searchright therefore does not fabricate configuration keys. Host-level
plan mode, auto-update and future upstream capabilities may be enabled only after
the installed version is observed and this lock is refreshed.

## Pinned workspace skills

The workspace uses the upstream skill-form plugin at commit
`6e8f9a860bcdd6a2c423473c12e745200688c633`, matching the portfolio's
Pelican-bench, Rare-venomics and ieMR-training installs. The Git submodule is
`.agents/plugins/conductor`; initialize it with:

```sh
git submodule update --init -- .agents/plugins/conductor
```

The local `.agents/skills/conductor-*/SKILL.md` entrypoints delegate to the
pinned upstream files and preserve Searchright's native evidence and archive
protocol. The earlier 0.3.0 Gemini host installer remains a separately recorded
historical baseline, not the workspace skill version. No global installation,
automatic update, or host discovery is implied by this gitlink.
