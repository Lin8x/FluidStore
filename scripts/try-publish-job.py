#!/usr/bin/env python3
"""Runs the steps of one job from the workflow FluidStore writes, except the one that sends. For CI."""
import os, shutil, subprocess, sys, tempfile, yaml

flow = yaml.safe_load(open(".github/workflows/fluidstore-publish.yml", encoding="utf-8"))
out = tempfile.mktemp()
open(out, "w").close()
for step in flow["jobs"][sys.argv[1]]["steps"]:
    if "run" not in step or step.get("name") == "Send it":
        continue
    print("==", step.get("name", "Get the release"), flush=True)
    windows = step.get("shell") == "pwsh"
    f = tempfile.NamedTemporaryFile("w", suffix=".ps1" if windows else ".sh", delete=False, encoding="utf-8", newline="\n")
    f.write(step["run"])
    f.close()
    run = ["pwsh", "-File", f.name] if windows else [shutil.which("bash"), "-eo", "pipefail", f.name]
    code = subprocess.call(run, cwd=step.get("working-directory", "."), env={**os.environ, "GITHUB_OUTPUT": out})
    if code:
        sys.exit(code)
