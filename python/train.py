"""Phase 7: trains the learned AI of one class with PPO (Stable-Baselines3), duel first,
then melee.

Each fight's opponents are drawn at its start (`Opponents`), each played by a policy of its
own class: for the trained class, the latest snapshot of the model being trained
(self-play), an older snapshot, or the utility AI, a third each, the utility AI alone until
the first snapshot; for another class, its latest trained model, or the utility AI if it has
none yet. The melee stage starts from the duel model, which joins its older versions. At the end, the model plays duels against the
utility AI and prints its win rate.

From the repo root inside python/.venv (pip install stable-baselines3), for each class:
    python python/train.py gladiateur duel --steps 2000000
    python python/train.py gladiateur melee --steps 2000000
Models and snapshots go to python/models/<class>/ (not committed); export.py turns them
into the game's ONNX models.

Curves (reward, fight length, losses, entropy, and the win rate against the utility AI
over `--live-check` duels at each snapshot, `check/win_rate`) go to python/models/<class>/logs/;
watch them live with: tensorboard --logdir python/models
Self-check: python python/train.py chasseur duel --steps 4096 --envs 2 --check 20
With --resume, a stage goes on from its own model: a second pass, once the other classes
are trained, makes the class meet their latest models. train_all.py chains every stage of
every class.
"""

import argparse
import os
import shutil
from collections import OrderedDict
from pathlib import Path

# One thread per process: the networks are small, and the processes of the environments
# (and of trainings run side by side) would otherwise fight over the cores, five times slower.
os.environ.setdefault("OMP_NUM_THREADS", "1")

import numpy as np
import torch
from stable_baselines3 import PPO
from stable_baselines3.common.callbacks import (
    BaseCallback,
    CallbackList,
    CheckpointCallback,
)
from stable_baselines3.common.monitor import Monitor
from stable_baselines3.common.vec_env import SubprocVecEnv

from lanista_env import FightEnv, utility_ai

torch.set_num_threads(1)

MODELS = Path(__file__).parent / "models"
DUEL_MODEL = "duel.zip"


class Opponents:
    """Plays each opponent of a fight with a policy of its own class, drawn at the fight's start.

    Opponents of the trained class (`fighter_class`) share one policy: the latest snapshot in
    `snapshots` (self-play), an older one, or the utility AI, a third each, the utility AI
    alone until the first snapshot. Those of another class are played by that class's latest
    trained model in `models` (its melee model, else its duel model), the utility AI if it has
    none. Only the `CACHE` policies last used stay loaded.
    """

    CACHE = 8

    def __init__(self, fighter_class, snapshots, models=MODELS):
        self.fighter_class, self.snapshots, self.models = fighter_class, snapshots, models
        self.loaded = OrderedDict()
        self.policies = []

    def load(self, path):
        """The policy saved at `path`, reloaded if the file changed since."""
        key = (path, path.stat().st_mtime_ns)
        if key in self.loaded:
            self.loaded.move_to_end(key)
        else:
            self.loaded[key] = PPO.load(path, device="cpu")
            if len(self.loaded) > self.CACHE:
                self.loaded.popitem(last=False)
        return self.loaded[key]

    def own_class(self, rng):
        saved = sorted(self.snapshots.glob("*.zip"), key=lambda p: p.stat().st_mtime)
        draw = rng.random()
        if not saved or draw < 1 / 3:
            return None
        return saved[-1] if draw < 2 / 3 else saved[rng.integers(len(saved))]

    def latest_model(self, fighter_class):
        for stage in ("melee", "duel"):
            path = self.models / fighter_class / f"{stage}.zip"
            if path.exists():
                return path
        return None

    def new_fight(self, rng, classes):
        """Draws the policy of each opponent, of `classes`."""
        paths = {c: self.latest_model(c) for c in set(classes) - {self.fighter_class}}
        paths[self.fighter_class] = self.own_class(rng)
        self.policies = [paths[c] and self.load(paths[c]) for c in classes]

    def __call__(self, observations):
        actions = [None] * len(observations)
        groups = {}
        for i, policy in enumerate(self.policies):
            if policy is not None:
                groups.setdefault(id(policy), (policy, []))[1].append(i)
        for policy, indices in groups.values():
            batch = np.array([observations[i] for i in indices], np.float32)
            for i, action in zip(indices, policy.predict(batch)[0], strict=True):
                actions[i] = int(action)
        return actions


def win_rate(model, fights, fighter_class):
    """Share of `fights` the model wins against the utility AI, playing its likeliest action."""
    env = FightEnv(utility_ai, fighter_class=fighter_class)
    wins = 0
    for seed in range(fights):
        observation, _ = env.reset(seed=seed)
        done = False
        while not done:
            action, _ = model.predict(observation, deterministic=True)
            observation, _, terminated, truncated, _ = env.step(action)
            done = terminated or truncated
        wins += int(env.env.over and env.env.fighting[0])
    return wins / fights


class LiveCheck(BaseCallback):
    """Logs the win rate against the utility AI every `every` calls."""

    def __init__(self, every, fights, fighter_class):
        super().__init__()
        self.every, self.fights, self.fighter_class = every, fights, fighter_class

    def _on_step(self):
        if self.fights and self.n_calls % self.every == 0:
            rate = win_rate(self.model, self.fights, self.fighter_class)
            self.logger.record("check/win_rate", rate)
        return True


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("fighter_class", metavar="class", help="a class key of data/classes.ron")
    parser.add_argument("stage", choices=["duel", "melee"])
    parser.add_argument("--steps", type=int, default=2_000_000)
    parser.add_argument("--envs", type=int, default=8)
    parser.add_argument("--snapshot-every", type=int, default=100_000, help="steps")
    parser.add_argument(
        "--check", type=int, default=1000, help="duels against the utility AI at the end; 0: none"
    )
    parser.add_argument(
        "--ent-coef", type=float, default=0.01, help="PPO's entropy bonus, to keep exploring"
    )
    parser.add_argument(
        "--gamma",
        type=float,
        default=0.999,
        help="PPO's discount per decision; lower, putting off a defeat pays, and a losing agent flees",
    )
    parser.add_argument(
        "--live-check", type=int, default=100, help="duels against the utility AI at each snapshot"
    )
    parser.add_argument(
        "--resume",
        action="store_true",
        help="go on from this stage's model (a second pass, facing the other classes' latest)",
    )
    args = parser.parse_args()

    melee = args.stage == "melee"
    models = MODELS / args.fighter_class
    snapshots = models / args.stage
    snapshots.mkdir(parents=True, exist_ok=True)
    opponents = Opponents(args.fighter_class, snapshots)
    # Monitor gives the curves of the fights' reward and length (rollout/ep_rew_mean, ep_len_mean).
    envs = SubprocVecEnv(
        [lambda: Monitor(FightEnv(opponents, melee, args.fighter_class))] * args.envs
    )
    envs.seed(0)
    logs = models / "logs"
    start = models / f"{args.stage}.zip" if args.resume else melee and models / DUEL_MODEL
    if melee and not args.resume:
        shutil.copy(models / DUEL_MODEL, snapshots / DUEL_MODEL)
    if start:
        model = PPO.load(
            start,
            envs,
            device="cpu",
            tensorboard_log=logs,
            ent_coef=args.ent_coef,
            gamma=args.gamma,
        )
    else:
        model = PPO(
            "MlpPolicy",
            envs,
            device="cpu",
            verbose=1,
            tensorboard_log=logs,
            ent_coef=args.ent_coef,
            gamma=args.gamma,
        )
    every = max(args.snapshot_every // args.envs, 1)
    callbacks = CallbackList(
        [
            CheckpointCallback(every, snapshots),
            LiveCheck(every, args.live_check, args.fighter_class),
        ]
    )
    model.learn(args.steps, callbacks, tb_log_name=args.stage, reset_num_timesteps=not start)
    model.save(models / args.stage)
    envs.close()
    if not args.check:
        print(f"{args.fighter_class} {args.stage}: trained, not checked (--check 0)")
        return
    rate = win_rate(model, args.check, args.fighter_class)
    print(
        f"{args.fighter_class} {args.stage}: {rate:.1%} of {args.check} duels won against the utility AI"
    )


if __name__ == "__main__":
    main()
