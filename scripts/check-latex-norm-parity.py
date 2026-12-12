#!/usr/bin/env python3
"""逐条对比 Python 参考版与 Rust 移植版的 LaTeX 归一化输出。

用法：
  cd ../drafftink-contracts && cargo build --release --example norm_latex
  python3 scripts/check-latex-norm-parity.py

可通过环境变量覆盖路径：
  LATEX_NORM_PY   Python 参考实现路径
  LATEX_NORM_RS   Rust 示例程序路径
"""

from __future__ import annotations

import importlib.util
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_PY = r"\\wsl.localhost\FedoraLinux-45\home\guo\mistaka_dataset\tools\latex_norm.py"
DEFAULT_RS = ROOT.parent / "drafftink-contracts/target/release/examples/norm_latex.exe"

CASES = [
    r"\frac{ 1 }{ 2 }",
    r"\mathrm{e}^{i\pi}",
    r"{\frac{a}{b}}",
    r"\left(\frac{1}{2}\right)",
    r"a_{ 1 } + b^{ 2 }",
    r"\dfrac{1}{2}",
    r"\boldsymbol{x} + \bm{y}",
    r"\int_{0}^{1} x^2 dx",
    r"\log{2}+\ln{3}",
    r"\sin{ x }",
    r"\tan{1}",
    r"\lim{ n }",
    r"\cdots",
    r"\ldots,",
    r"\tfrac{1}{2}.",
    r"\left\{\frac{a}{b}\right\}",
    r"{}",
    r"",
    r"   ",
]


def load_reference(path: pathlib.Path):
    if not path.exists():
        raise SystemExit(f"Python 参考实现不存在: {path}\n请设置 LATEX_NORM_PY")
    spec = importlib.util.spec_from_file_location("latex_norm_reference", path)
    if spec is None or spec.loader is None:
        raise SystemExit(f"无法加载 Python 参考实现: {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    norm = getattr(module, "norm_latex", None)
    if not callable(norm):
        raise SystemExit(f"{path} 未导出 norm_latex()")
    return norm


def main() -> int:
    py_path = pathlib.Path(os.environ.get("LATEX_NORM_PY", DEFAULT_PY))
    rs_path = pathlib.Path(os.environ.get("LATEX_NORM_RS", str(DEFAULT_RS)))
    norm_latex = load_reference(py_path)

    if not rs_path.exists():
        raise SystemExit(
            f"Rust 示例程序不存在: {rs_path}\n"
            "先运行: cd ../drafftink-contracts && cargo build --release --example norm_latex"
        )

    expected = [norm_latex(case) for case in CASES]
    proc = subprocess.run(
        [str(rs_path)],
        input="\n".join(CASES),
        text=True,
        encoding="utf-8",
        capture_output=True,
        check=True,
    )
    actual = proc.stdout.splitlines()
    if len(actual) < len(CASES):
        actual += [""] * (len(CASES) - len(actual))

    failures = 0
    for case, py_value, rs_value in zip(CASES, expected, actual):
        ok = py_value == rs_value
        if not ok:
            failures += 1
        print(("OK  " if ok else "FAIL"), repr(case), "py:", repr(py_value), "rust:", repr(rs_value))

    print(f"cases: {len(CASES)}, failures: {failures}")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
