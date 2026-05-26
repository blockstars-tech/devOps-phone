mod http;
mod vm;

pub use http::run_http_check;
pub use vm::run_vm_check;

#[derive(Debug)]
pub struct CheckResult {
    pub name: String,
    pub ok: bool,
    pub message: String,
}
