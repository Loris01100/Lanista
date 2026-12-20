"""Phase 7: the whole training, to leave running unwatched (a night): every class of
data/classes.ron trained side by side, a stage at a time, then exported.

1. duel, every class at once (the other classes still played by the utility AI);
2. melee from each duel model (the other classes played by their duel models);
3. a second melee pass (--resume), facing the other classes' melee models;
4. export.py --version N, the networks' .json included.

Each run's output goes to python/models/<class>/<stage>.log; the script stops at the first
run that fails. python/models/ is emptied first, unless --keep. Watch the curves with
tensorboard --logdir python/models.

From the repo root inside python/.venv, after maturin develop --release -m crates/lanista_py/Cargo.toml:
    python python/train_all.py --version 1
Then: cargo run --release -p tools --bin learned -- --duels 10000 --min-win-rate 60 --min-recruit-win-rate 40 --replays 20
"""

import argparse
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from export import ASSETS
from lanista_env import FightEnv
from train import MODELS

HERE = Path(__file__).parent


def run_stage(classes, stage, steps, envs, resume=False):
    """Trains `stage` for every class of `classes` at once; stops on the first failure."""
    runs = []
    for fighter_class in classes:
        log = MODELS / fighter_class / f"{stage}{'-resumed' if resume else ''}.log"
        log.parent.mkdir(parents=True, exist_ok=True)
        command = [sys.executable, str(HERE / "train.py"), fighter_class, stage]
        command += ["--steps", str(steps), "--envs", str(envs)]
        command += ["--resume"] if resume else []
        with log.open("w") as out:
            runs.append((fighter_class, log, subprocess.Popen(command, stdout=out, stderr=out)))
    for fighter_class, log, run in runs:
        if run.wait() != 0:
            for _, _, other in runs:
                other.kill()
            sys.exit(f"{fighter_class} {stage} failed, see {log}")
        print(log.read_text().strip().splitlines()[-1], flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", type=int, required=True, help="the exported models' version")
    parser.add_argument("--duel-steps", type=int, default=4_000_000)
    parser.add_argument("--melee-steps", type=int, default=4_000_000)
    parser.add_argument("--second-pass-steps", type=int, default=2_000_000)
    parser.add_argument(
        "--envs", type=int, help="environments per class; default: the cores shared out"
    )
    parser.add_argument("--keep", action="store_true", help="keep python/models/ as it is")
    args = parser.parse_args()

    classes = FightEnv().env.class_keys
    envs = args.envs or max((os.cpu_count() or 1) // len(classes), 1)
    if not args.keep and MODELS.exists():
        shutil.rmtree(MODELS)
    start = time.monotonic()
    stages = [
        ("duel", args.duel_steps, False),
        ("melee", args.melee_steps, False),
        ("melee", args.second_pass_steps, True),
    ]
    for stage, steps, resume in stages:
        print(f"{stage}{' (second pass)' if resume else ''}: {steps} steps, {envs} envs per class")
        run_stage(classes, stage, steps, envs, resume)
        print(f"  {(time.monotonic() - start) / 3600:.1f} h so far", flush=True)
    for fighter_class in classes:
        for level in ("recruit", "veteran"):
            (ASSETS / f"{fighter_class}-{level}.json").unlink(missing_ok=True)
    subprocess.run(
        [sys.executable, str(HERE / "export.py"), "--version", str(args.version)], check=True
    )
    missing = [c for c in classes if not (ASSETS / f"{c}-veteran.json").exists()]
    if missing:
        sys.exit(f"not exported: {', '.join(missing)} (no duel snapshot? --duel-steps too low)")


if __name__ == "__main__":
    main()
