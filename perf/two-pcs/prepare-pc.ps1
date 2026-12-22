# Prepares a Windows PC to be driven by the test container
# (docs/testing/DEUX-PC.md). prepare-lxc.sh gives the line that runs it, in
# PowerShell opened as an administrator. For a PC that holds nothing of
# anybody's: the container becomes its administrator.
param(
    [Parameter(Mandatory)] [string] $Container,
    [Parameter(Mandatory)] [string] $Key
)
$ErrorActionPreference = 'Stop'
# Out of anybody's reach but the administrators': the system's account runs
# what is in there.
$Folder = Join-Path $env:ProgramFiles 'ZyrDesk bench'

function T($french, $english) {
    if ((Get-UICulture).TwoLetterISOLanguageName -eq 'fr') { $french } else { $english }
}
function Say($what) { Write-Host "==> $what" -ForegroundColor Cyan }
function Set-Value($path, $name, $value, $type = 'DWord') {
    if (-not (Test-Path $path)) { New-Item -Path $path -Force | Out-Null }
    New-ItemProperty -Path $path -Name $name -Value $value -PropertyType $type -Force | Out-Null
}
function Invoke-Tool($program) {
    & $program @args | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "$program $args : $LASTEXITCODE" }
}

$me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw (T 'Ouvrez PowerShell en administrateur.' 'Open PowerShell as an administrator.')
}
if ($Container -notmatch '^\d+(\.\d+){3}$') { throw "-Container: $Container" }
if ($Key -notmatch '^ssh-ed25519 [A-Za-z0-9+/=]+$') { throw '-Key' }

Say (T 'Accès SSH, depuis le conteneur seulement' 'SSH access, from the container only')
$capability = Get-WindowsCapability -Online -Name 'OpenSSH.Server*'
if ($capability.State -ne 'Installed') {
    Add-WindowsCapability -Online -Name $capability.Name | Out-Null
}
Set-Service sshd -StartupType Automatic
# Its first start writes its configuration.
Start-Service sshd
$ssh = Join-Path $env:ProgramData 'ssh'
$allowed = "from=`"$Container`" $Key"
$administrators = Join-Path $ssh 'administrators_authorized_keys'
Set-Content -Path $administrators -Value $allowed -Encoding ascii
Invoke-Tool icacls $administrators /inheritance:r /grant '*S-1-5-32-544:F' '*S-1-5-18:F'
# The account's own file as well: which of the two is read depends on the
# language of Windows, which names its administrators in it.
$own = Join-Path $env:USERPROFILE '.ssh'
New-Item -ItemType Directory -Path $own -Force | Out-Null
Set-Content -Path (Join-Path $own 'authorized_keys') -Value $allowed -Encoding ascii
$configuration = Join-Path $ssh 'sshd_config'
# Both ways a password can be asked for. First in the file, where they win.
$keyOnly = 'PasswordAuthentication no', 'KbdInteractiveAuthentication no'
$others = @(Get-Content $configuration | Where-Object { $_ -notin $keyOnly })
Set-Content -Path $configuration -Value ($keyOnly + $others) -Encoding ascii
Set-Value 'HKLM:\SOFTWARE\OpenSSH' 'DefaultShell' `
    "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" 'String'
Get-NetFirewallRule -Name 'OpenSSH-Server-In-TCP' -ErrorAction SilentlyContinue | Disable-NetFirewallRule
Get-NetFirewallRule -Name 'ZyrDesk-Bench-SSH' -ErrorAction SilentlyContinue | Remove-NetFirewallRule
New-NetFirewallRule -Name 'ZyrDesk-Bench-SSH' -DisplayName 'ZyrDesk bench (SSH)' -Direction Inbound `
    -Action Allow -Protocol TCP -LocalPort 22 -RemoteAddress $Container -Profile Any | Out-Null
Restart-Service sshd

Say (T 'Jamais de veille' 'Never asleep')
foreach ($what in 'standby-timeout-ac', 'hibernate-timeout-ac', 'monitor-timeout-ac', 'disk-timeout-ac') {
    Invoke-Tool powercfg /change $what 0
}
Invoke-Tool powercfg /hibernate off

Say (T 'Réseau privé' 'Private network')
$card = (Find-NetRoute -RemoteIPAddress $Container | Select-Object -First 1).InterfaceIndex
$network = Get-NetConnectionProfile -InterfaceIndex $card
if ($network.NetworkCategory -eq 'Public') {
    Set-NetConnectionProfile -InterfaceIndex $card -NetworkCategory Private
}
if ((Get-NetAdapter -InterfaceIndex $card).PhysicalMediaType -ne '802.3') {
    Write-Warning (T 'Ce PC ne passe pas par un câble : les mesures seront celles du Wi-Fi.' `
        'This PC is not on a cable: what is measured will be the Wi-Fi.')
}

Say (T 'Redémarrage tout seul après un plantage' 'Restarts by itself after a crash')
$crash = 'HKLM:\SYSTEM\CurrentControlSet\Control\CrashControl'
Set-Value $crash 'AutoReboot' 1
Set-Value $crash 'CrashDumpEnabled' 3
# Straight back to Windows, and not to the repair screen where nobody is.
Invoke-Tool bcdedit /set '{current}' recoveryenabled No
Invoke-Tool bcdedit /set '{current}' bootstatuspolicy IgnoreAllFailures
Set-Value 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU' 'NoAutoRebootWithLoggedOnUsers' 1
$dumps = Join-Path $Folder 'dumps'
New-Item -ItemType Directory -Path $dumps -Force | Out-Null
foreach ($program in 'ZyrDesk.exe', 'zyrdeskd.exe', 'zyr-cli.exe') {
    $kept = "HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\$program"
    Set-Value $kept 'DumpFolder' $dumps 'ExpandString'
    Set-Value $kept 'DumpType' 1
    Set-Value $kept 'DumpCount' 10
}

Say (T 'Redémarrage tout seul si le réseau est perdu' 'Restarts by itself if the network is lost')
$watchdog = Join-Path $Folder 'watchdog.ps1'
Set-Content -Path $watchdog -Encoding ascii -Value @'
# Restarts this PC once when neither the container nor the router has
# answered for a quarter of an hour, and not again until one of them has.
param([string] $Container)
$count = Join-Path $PSScriptRoot 'silent.txt'
$restarted = Join-Path $PSScriptRoot 'restarted.txt'
$router = (Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue |
    Sort-Object RouteMetric | Select-Object -First 1).NextHop
foreach ($address in @($Container, $router) | Where-Object { $_ }) {
    if (Test-Connection -ComputerName $address -Count 2 -Quiet) {
        Remove-Item $count, $restarted -ErrorAction SilentlyContinue
        return
    }
}
$silent = 1
if (Test-Path $count) { $silent += [int](Get-Content $count) }
Set-Content -Path $count -Value $silent
if ($silent -ge 3 -and -not (Test-Path $restarted)) {
    Set-Content -Path $restarted -Value (Get-Date -Format o)
    Restart-Computer -Force
}
'@
$action = New-ScheduledTaskAction -Execute 'powershell.exe' `
    -Argument "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$watchdog`" -Container $Container"
$trigger = New-ScheduledTaskTrigger -Once -At (Get-Date) -RepetitionInterval (New-TimeSpan -Minutes 5)
$system = New-ScheduledTaskPrincipal -UserId 'S-1-5-18' -LogonType ServiceAccount -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries `
    -ExecutionTimeLimit (New-TimeSpan -Minutes 2)
Register-ScheduledTask -TaskName 'ZyrDesk bench watchdog' -Action $action -Trigger $trigger `
    -Principal $system -Settings $settings -Force | Out-Null

$address = (Get-NetIPAddress -InterfaceIndex $card -AddressFamily IPv4 | Select-Object -First 1).IPAddress
Say (T 'Prêt. À donner à Claude :' 'Ready. To give to Claude:')
Get-CimInstance Win32_VideoController | ForEach-Object { Write-Host "    $($_.Name), $($_.DriverVersion)" }
Write-Host "    $env:COMPUTERNAME : $env:USERNAME@$address"
Write-Host ''
Write-Host (T 'Il reste à faire ouvrir la session toute seule au démarrage, avec l''outil de Microsoft :' `
    'What is left is having the session opened by itself at start, with Microsoft''s own tool:')
Write-Host '    https://learn.microsoft.com/sysinternals/downloads/autologon'
