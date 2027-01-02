# ADR：7z AES-256 口令编码（UTF-16LE）修复

- 状态：已采纳（task-34）
- 日期：2027-01-02
- 范围：`crates/format/tuckvyn-format-sevenz`、验收 fixtures/tests/脚本与互操作报告
- 关联：`docs/v0.2-interop-report.md` §3.2、task-28（发现）、task-34（修复）、task-35（TAR GBK 解码）

## 背景

task-28 的双向互操作矩阵发现：7-Zip 26.07 与 Bandizip 7.36 创建的 AES-256 7z，Tuckvyn `list`/`test`/`extract` 均报 `E_WRONG_PASSWORD`；Tuckvyn 创建的 AES-256 7z 被 7-Zip 与 Bandizip 拒绝（密码错误）。`7z l -slt` 显示双方 `Method = LZMA2:.. 7zAES:19`，coder 顺序与头布局一致，且同一库的自读自写通过，因此问题只在密钥派生输入。

## 根因

`sevenz-rust2` 0.30.0 的 AES-256 KDF 按 7z 规范使用 **UTF-16LE** 编码的口令字节；旧实现把 CLI 传入的 UTF-8 字节经 `Password::from_raw` 直接送入 KDF。对纯 ASCII 口令两种编码相同，对含非 ASCII 口令（如 `密码π-Interop!`）以及依赖同一路径的 ASCII 往返校验都会派生错误密钥。这解释了 ASCII 口令下外部工具仍失败的现象：Tuckvyn 写入时用的 KDF 输入与 7-Zip/Bandizip 不一致。

## 决策

在 `tuckvyn-format-sevenz` 的密码边界统一编码：`password.rs` 负责把用户口令（Rust `&str`）转换为 UTF-16LE 字节，KDF 只接收该编码；`reader.rs` 与 `writer.rs` 都走同一入口，避免读写分叉。新增单元测试覆盖 BMP 字符与补充平面字符（代理对），如 `a🔐b` → 8 字节 UTF-16LE。

不改动：

- KDF 迭代数、盐长度与 7zAES coder 参数（与 7-Zip/Bandizip 保持一致）；
- 不支持加密头写入（`supports_encrypted_headers=false`）——`-mhe=on` 仅验证 7-Zip 创建 → Tuckvyn 读取；
- CLI 口令传递语法（`--password` / `TUCKUYN_PASSWORD`）与错误码 `E_WRONG_PASSWORD`。

## 备选方案

1. 在 CLI 层把口令转 UTF-16LE 再传入：只修 CLI，库级调用者仍错，且读写易分叉；放弃。
2. 在 `sevenz-rust2` 内打补丁：上游依赖改动不可控、影响面大；放弃。
3. 仅对非 ASCII 口令转码：ASCII 往返失败说明必须统一，全部口令一律 UTF-16LE；采纳统一入口。

## 验证

- 单元测试：`cargo test -p tuckvyn-format-sevenz`（password 4、roundtrip 8）通过。
- 新增 `crates/tuckvyn-acceptance/tests/sevenz_encryption_interop.rs`：驱动真实 CLI，覆盖 LZMA2/Store × ASCII/Unicode 口令的创建→list→test→extract，含空文件、空目录、嵌套与 Unicode 文件名；错误口令 `test`/`extract` 必须以 `E_WRONG_PASSWORD` 拒绝且不残留输出；正确口令逐字节还原。
- 矩阵：`pwsh scripts/interop-external.ps1 -UpdateFixtures -RunRustTest -UpdateReport`（hp 模式）终版 **PASS=181 FAIL=0 SKIP=0**，`external_interop` 与 `sevenz_encryption_interop` 均 PASS。7z AES 覆盖：7-Zip/Bandizip/Tuckvyn 三方创建，LZMA2 与 Store，默认 ASCII `secret123`、Unicode `密码π-Interop!`、替代 ASCII `Tuckvyn-7z-AES_2027!`，7-Zip 加密头，以及错误口令负向（Tuckvyn、7-Zip、Bandizip 均拒绝）。
- 固定样本：`crates/tuckvyn-acceptance/fixtures/external/`（44 个归档 + manifest，均 < 2 MiB，总计 < 1 MiB）。

## 残留限制

- 7-Zip 的 `-p:secret` 会把冒号计入密码；脚本统一用 `-p<password>`（7-Zip）与 `-p:<password>`（Bandizip）。
- 未覆盖空口令、超长口令、非法 UTF-8 字节、部分条目加密、非默认 KDF 迭代数、多卷/自解压。
- Bandizip TAR/TGZ 的 `?` 文件名是外部工具写入时的有损编码，不是本 ADR 的 7z 口令问题；见互操作报告 §3.3 与 `adr-tar-name-encoding.md`。
