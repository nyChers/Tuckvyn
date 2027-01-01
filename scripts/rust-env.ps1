# Source this file before running cargo/rustc on this machine:
#   . .\scripts\rust-env.ps1
# The toolchain lives outside the workspace so worktrees share one installation.
$env:RUSTUP_HOME = 'D:\rust\rustup'
$env:CARGO_HOME = 'D:\rust\cargo'
if ($env:PATH -notlike '*D:\rust\cargo\bin*') { $env:PATH = "D:\rust\cargo\bin;$env:PATH" }
if (-not $env:HTTPS_PROXY) { $env:HTTPS_PROXY = 'http://127.0.0.1:7890' }
if (-not $env:HTTP_PROXY) { $env:HTTP_PROXY = 'http://127.0.0.1:7890' }
