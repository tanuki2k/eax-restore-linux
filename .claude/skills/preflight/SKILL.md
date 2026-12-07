---
name: preflight
description: Run the CI checks that match the current changes, locally, before pushing eax-restore-linux. Use when asked for a preflight, to check whether CI will pass, or before a push the user asked for.
---

# Preflight

Run what CI would run for these changes. This only reports: don't fix, format,
rebuild committed files, commit or push unless the user asks.

1. **List the changed files:** `git status --short` (including untracked) and
   `git diff --name-only @{upstream}...HEAD` for unpushed commits. With no
   upstream, compare with `refs/heads/dev` (a tag is also named `dev`).
2. **Pick the workflows.** Read `.github/workflows/test.yml`, `core.yml` and
   `game-database.yml`. A workflow applies when a changed file matches its
   `paths:`. One change often triggers more than one. If none apply, say so and
   stop.
3. **Run each `run:` step** of those workflows, in order, from the step's
   working directory, with the commands copied from the file. Differences here:
   - Skip steps that install tools. If a tool is missing, report that check as
     not run.
   - In place of the two `check-jsonschema` steps, if that command is missing,
     run the Python below. It needs the `jsonschema` module.
   - Keep going after a failure, so one run reports everything. If the build
     fails, mark the checks that need `dist/` as not run.

```bash
python3 - <<'PY'
import glob, json, sys
from jsonschema.validators import validator_for
schema = json.load(open("data/schema.json"))
cls = validator_for(schema)
cls.check_schema(schema)
bad = 0
for f in sorted(glob.glob("data/games/*.json") + glob.glob("data/drafts/*.json")):
    for e in cls(schema).iter_errors(json.load(open(f))):
        print(f"{f}: {e.json_path}: {e.message}")
        bad = 1
sys.exit(bad)
PY
```

## Report

One line per check: passed, failed or not run (with the reason), then the
relevant output of each failure. These run against the working tree, so name any
uncommitted or untracked files that a push wouldn't include. Local tool versions
and the system differ from CI's `ubuntu-latest`, so a local pass doesn't
guarantee a CI pass.
