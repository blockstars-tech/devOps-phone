use crate::legacy::CheckResult;
use crate::config::VmCheckConfig;

pub async fn run_vm_check(check: &VmCheckConfig) -> CheckResult {
    CheckResult {
        name: check.name.clone(),
        ok: true,
        message: format!(
            "VM check placeholder for {}@{} with checks {:?}",
            check.user, check.host, check.checks
        ),
    }
}