//! Puts the RP2350 RISC-V linker script where the linker can find it.

use std::path::PathBuf;

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("rp235x_riscv.x"), include_bytes!("rp235x_riscv.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rerun-if-changed=rp235x_riscv.x");
}
