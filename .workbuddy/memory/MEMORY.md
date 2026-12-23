# 项目长期约定

## 纯函数抽取四步法（用户 2026-12-07 明确总结）

1. **识别边界**：先确认目标是纯函数——输入 `&str`、输出 `String`，无 IO、无日志、无网络、不改全局状态；判断标准是能单独复制到新文件仍可运行。
2. **选择归宿**：按复用边界决定位置，而不是按来源位置。Python 参考实现保留在 `~/mistaka_dataset/tools/latex_norm.py`；Rust 运行时实现放工作目录上层的统一 `drafftink-contracts` crate，作为唯一 Rust 事实来源；产品仓库只用 path 依赖引用，不保留本地副本。命名遵循「文件名 = 功能名」「函数名 = 动作」，避免 `utils.py` / `process()` 这类泛化命名。
3. **解耦依赖树**：抽出的是依赖树而非单行。例如 `norm_latex()` 必须一起带走 `strip_outer_braces()`；标准库依赖（如 `re` / `regex`）不用带走。
4. **定义接口**：模块同时支持「库模式」和「脚本模式」——Python 用 `if __name__ == "__main__":` 自测；Rust 用 `#[cfg(test)]` 与 `examples/norm_latex.rs` 逐行对比工具。

## 验证要求

- 跨语言移植必须以 Python 为参考实现、Rust 为移植实现，二者通过一致性测试。
- 修改归一化逻辑后按三层验证：模块自测 → 3075 条评测回归（EM 应保持约 47.25%）→ Python/Rust 样例逐条对比。
- 用户要求所有编译验证使用 release 配置：`cargo fmt --check`、`cargo clippy --workspace --all-targets --release -- -D warnings`、`cargo test --release --workspace`、前端 `npm run build`、Android `:app:assembleRelease`。
- 任何改动务必提交 Git；提交后查看 CI 结果，失败则读取报错并修复直到 CI 通过。

## CI / Release 约定（用户 2026-12-23 明确）

- macOS 从主 CI 拆出，独立 `.github/workflows/macos.yml` 手动触发；主 CI 仅 rust / Linux / Windows / Android。
- 发布仅由 `workflow_dispatch` 手动触发，`channel` 必选 `nightly` / `stable`，无默认值。
- GitHub tag 格式：`<channel>-<YYMMDD>-<N>`，如 `nightly-261223-1`；`N` 为当天同通道第几次构建，从 1 开始。不再带 `-ocr` 后缀。
- GitCode tag 推送与镜像发布为非阻塞告警，GitHub Release 为主产物。

