# Environment for the cuda-oxide kernel crate; source it from bash
# cargo-oxide and its one-slot backend cache live under a project-owned CARGO_HOME
W=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
export TLAGPU_ROOT=$W
export TLAGPU_OXIDE_REPO=https://github.com/praveenperera/cuda-rust.git
export TLAGPU_OXIDE_REV=4e267d0ee72d940d363c677ae47b039757939065
export TLAGPU_TOOLCHAIN=1.99.1
export CARGO_HOME=$HOME/.cache/tla-gpu/cargo-oxide-${TLAGPU_OXIDE_REV:0:12}
# on disk, not tmpfs
export TLAGPU_TARGET=${TLAGPU_TARGET:-$HOME/.cache/tla-gpu/target}
export CUDA_HOME=${CUDA_HOME:-/usr/local/cuda}
export PATH=$CARGO_HOME/bin:$CUDA_HOME/bin:$PATH
export LIBCLANG_PATH=${LIBCLANG_PATH:-/usr/lib/llvm-21/lib}
export CUDA_OXIDE_LIBDEVICE=${CUDA_OXIDE_LIBDEVICE:-$CUDA_HOME/nvvm/libdevice/libdevice.10.bc}
unset RUSTUP_TOOLCHAIN CARGO RUSTC
