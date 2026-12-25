// User-controlled, per-account Task Scheduler entry. No registry/UAC policy changes.
use std::{
    os::windows::process::CommandExt,
    process::Command,
    sync::atomic::{AtomicU8, Ordering},
};
static STATE: AtomicU8 = AtomicU8::new(0);
pub fn status() -> u8 {
    STATE.load(Ordering::Acquire)
}
// 0 unknown, 1 off, 2 on, 3 working, 4 error, 5 moved
pub fn request(enable: Option<bool>) {
    let old = STATE.swap(3, Ordering::AcqRel);
    if old == 3 {
        return;
    }
    std::thread::spawn(move || {
        let result = (|| {
            let exe = std::env::current_exe().ok()?;
            let dir = exe.parent()?;
            let command = r#"
$ErrorActionPreference='Stop'
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$name='IsleCue-'+$sid
$marker='IsleCue user-approved startup'
# Prior own task names are recognized exclusively for explicit enable/disable migration.
$legacy=@()
foreach($prior in @(@{Name='RustIsland-';Marker='Rust Island user-approved startup'},@{Name='SmartIsland-';Marker='Smart Island user-approved startup'})){
 $candidate=Get-ScheduledTask -TaskName ($prior.Name+$sid) -TaskPath '\' -ErrorAction SilentlyContinue
 if($candidate -and $candidate.Description -eq $prior.Marker){$legacy+=@($candidate)}
}
$t=Get-ScheduledTask -TaskName $name -TaskPath '\' -ErrorAction SilentlyContinue
if($t -and $t.Description -ne $marker){throw 'Unexpected existing task'}
if($env:ISLECUE_STARTUP_MODE -eq 'on'){
 $a=New-ScheduledTaskAction -Execute $env:ISLECUE_STARTUP_EXE -WorkingDirectory $env:ISLECUE_STARTUP_DIR
 $g=New-ScheduledTaskTrigger -AtLogOn -User $sid
 $p=New-ScheduledTaskPrincipal -UserId $sid -LogonType Interactive -RunLevel Highest
 $s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
 Register-ScheduledTask -TaskName $name -TaskPath '\' -Action $a -Trigger $g -Principal $p -Settings $s -Description $marker -Force | Out-Null
 foreach($entry in $legacy){Unregister-ScheduledTask -TaskName $entry.TaskName -TaskPath '\' -Confirm:$false}
}elseif($env:ISLECUE_STARTUP_MODE -eq 'off'){
 if($t){Unregister-ScheduledTask -TaskName $name -TaskPath '\' -Confirm:$false}
 foreach($entry in $legacy){Unregister-ScheduledTask -TaskName $entry.TaskName -TaskPath '\' -Confirm:$false}
 $legacy=@()
}
$t=Get-ScheduledTask -TaskName $name -TaskPath '\' -ErrorAction SilentlyContinue
if(!$t -and @($legacy | Where-Object {$_.State -ne 'Disabled'}).Count -gt 0){'MOVED'}
elseif(!$t -or $t.State -eq 'Disabled'){'OFF'}
elseif($t.Actions.Count -eq 1 -and $t.Actions[0].Execute -eq $env:ISLECUE_STARTUP_EXE){'ON'}
else{'MOVED'}
"#;
            let system = crate::security::system_dir()?;
            let powershell = system.join(r"WindowsPowerShell\v1.0\powershell.exe");
            let modules = system.join(r"WindowsPowerShell\v1.0\Modules");
            let out = Command::new(powershell)
                .args(["-NoProfile", "-NonInteractive", "-Command", command])
                .env("PSModulePath", modules)
                .env(
                    "ISLECUE_STARTUP_MODE",
                    match enable {
                        Some(true) => "on",
                        Some(false) => "off",
                        None => "query",
                    },
                )
                .env("ISLECUE_STARTUP_EXE", &exe)
                .env("ISLECUE_STARTUP_DIR", dir)
                .creation_flags(0x08000000)
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            match String::from_utf8_lossy(&out.stdout).trim() {
                "ON" => Some(2),
                "OFF" => Some(1),
                "MOVED" => Some(5),
                _ => None,
            }
        })();
        STATE.store(result.unwrap_or(4), Ordering::Release);
    });
}
