#!/usr/bin/env python3
"""用已有评测 JSONL 的 pred_raw/gold_raw 重算归一化指标，验证归一化改动没有漂移。

用法：
  python3 scripts/regress-latex-norm-on-eval.py \
      --input ~/mistaka_dataset/eval_pp_formulanet_baseline_3075.jsonl \
      --limit 3075 --expect-em 47.25

路径可通过 --py 或环境变量 LATEX_NORM_PY 覆盖。
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import pathlib
import sys

DEFAULT_PY = "//wsl.localhost/FedoraLinux-45/home/guo/mistaka_dataset/tools/latex_norm.py"
DEFAULT_INPUT = "//wsl.localhost/FedoraLinux-45/home/guo/mistaka_dataset/eval_pp_formulanet_baseline_3075.jsonl"


def load_norm(path: str):
    p = pathlib.Path(path)
    if not p.exists():
        raise SystemExit(f"Python 参考实现不存在: {p}")
    spec = importlib.util.spec_from_file_location("latex_norm_reference", p)
    if spec is None or spec.loader is None:
        raise SystemExit(f"无法加载 Python 参考实现: {p}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    norm = getattr(module, "norm_latex", None)
    if not callable(norm):
        raise SystemExit(f"{p} 未导出 norm_latex()")
    return norm


def edit_distance(a: str, b: str) -> float:
    if not a and not b:
        return 0.0
    if not a or not b:
        return 1.0
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        cur = [i] + [0] * len(b)
        for j, cb in enumerate(b, 1):
            cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (ca != cb))
        prev = cur
    return prev[-1] / max(len(a), len(b))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--input", default=DEFAULT_INPUT)
    ap.add_argument("--limit", type=int, default=3075)
    ap.add_argument("--expect-em", type=float, default=None, help="期望 EM 百分数，例如 47.25")
    ap.add_argument("--py", default=os.environ.get("LATEX_NORM_PY", DEFAULT_PY))
    args = ap.parse_args()

    norm_latex = load_norm(args.py)
    input_path = pathlib.Path(args.input)
    if not input_path.exists():
        raise SystemExit(f"评测结果不存在: {input_path}")

    records = []
    with input_path.open(encoding="utf-8") as f:
        for line in f:
            if line.strip():
                records.append(json.loads(line))
    if args.limit > 0:
        records = records[: args.limit]
    if not records:
        raise SystemExit("没有可评测记录")

    em_hit = 0
    ed_sum = 0.0
    norm_mismatch = 0
    em_mismatch = 0
    for rec in records:
        pred = norm_latex(rec.get("pred_raw", ""))
        gold = norm_latex(rec.get("gold_raw", ""))
        em = int(pred == gold)
        em_hit += em
        ed_sum += edit_distance(pred, gold)
        if (pred, gold) != (rec.get("pred_norm"), rec.get("gold_norm")):
            norm_mismatch += 1
        if em != rec.get("em"):
            em_mismatch += 1

    em_pct = em_hit / len(records) * 100
    ed = ed_sum / len(records)
    print(f"input: {input_path}")
    print(f"norm:  {args.py}")
    print(f"n={len(records)} EM={em_pct:.2f}% ED={ed:.4f}")
    print(f"norm_mismatch={norm_mismatch} em_mismatch={em_mismatch}")

    if args.expect_em is not None and abs(em_pct - args.expect_em) > 0.01:
        print(f"FAIL: EM {em_pct:.2f}% != expected {args.expect_em:.2f}%")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
