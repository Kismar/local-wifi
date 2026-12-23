# Builds with the C# compiler that is part of Windows. No SDK is necessary.
$ErrorActionPreference = 'Stop'
$fw = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$md = "$env:WINDIR\System32\WinMetadata"
& "$fw\csc.exe" /nologo /platform:x64 "/out:$PSScriptRoot\LocalWifi.exe" `
  "/r:$fw\System.Runtime.dll" "/r:$fw\System.Runtime.InteropServices.WindowsRuntime.dll" "/r:$fw\System.Threading.Tasks.dll" "/r:$fw\System.Runtime.WindowsRuntime.dll" `
  "/r:$md\Windows.Foundation.winmd" "/r:$md\Windows.Devices.winmd" "/r:$md\Windows.Security.winmd" "/r:$md\Windows.Networking.winmd" `
  "$PSScriptRoot\LocalWifi.cs"
if ($LASTEXITCODE) { throw "Build failed: $LASTEXITCODE" }
"Built $PSScriptRoot\LocalWifi.exe"
