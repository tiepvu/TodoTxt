# Adds or removes a folder in the user's PATH. ASCII only: Windows PowerShell 5
# does not read files without a BOM as UTF-8.
param([string]$Action, [string]$Dir)
$ErrorActionPreference = 'Stop'

$key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
# Keep entries such as %USERPROFILE%\bin unexpanded
$old = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
$kind = [Microsoft.Win32.RegistryValueKind]::ExpandString
if ($key.GetValueNames() -contains 'Path') { $kind = $key.GetValueKind('Path') }

$same = { $_.TrimEnd('\') -eq $Dir.TrimEnd('\') }
$parts = @($old.Split(';') | Where-Object { $_ -ne '' })
$present = @($parts | Where-Object $same).Count -gt 0

if ($Action -eq 'add' -and -not $present) {
  $new = ($parts + $Dir) -join ';'
} elseif ($Action -eq 'remove' -and $present) {
  $new = @($parts | Where-Object { -not (& $same) }) -join ';'
} else {
  exit 0
}
$key.SetValue('Path', $new, $kind)
$key.Close()
# Deleting a variable that does not exist only broadcasts the change to running programs
[Environment]::SetEnvironmentVariable('TODO_PATH_CHANGED', $null, 'User')
