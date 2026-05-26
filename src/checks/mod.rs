pub mod http;
pub mod vm;

#[derive(Debug)]
pub struct CheckResult {
    pub name: String,
    pub ok: bool,
    pub message: String,
}   

