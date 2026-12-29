# Installs agentdisk for the current user on Windows.
#
# Release binary, no Rust needed:
#   irm https://raw.githubusercontent.com/laaielichter/Agentdisk/main/scripts/install.ps1 | iex
# It checks the download against SHA256SUMS.txt and puts agentdisk.exe in
# %LOCALAPPDATA%\Programs\agentdisk, which it adds to your user PATH.
#   $env:AGENTDISK_VERSION       a certain version instead of the latest, for example v0.4.0
#   $env:AGENTDISK_INSTALL_DIR   another folder (PATH is then left alone)
#   $env:AGENTDISK_DOWNLOAD_URL  a mirror: a folder with the archives and SHA256SUMS.txt
#
# From source, in a checkout of the repo (needs Rust, https://rustup.rs):
#   .\scripts\install.ps1
# Installs to %USERPROFILE%\.cargo\bin, which rustup puts on PATH.

# In a function, so `irm | iex` leaves the settings of your session as they were.
function Install-Agentdisk($root) {
  $ErrorActionPreference = "Stop"
  $ProgressPreference = "SilentlyContinue"

  if ($root -and (Test-Path (Join-Path $root "Cargo.toml"))) {
    Push-Location $root
    try {
      cargo install --locked --path crates/agentdisk-cli
      if ($LASTEXITCODE -ne 0) { throw "cargo install failed" }
    } finally { Pop-Location }
    agentdisk --version
    Write-Host "Installed. Try: agentdisk scan" -ForegroundColor Green
    return
  }

  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
  $repo = "https://github.com/laaielichter/Agentdisk"
  if ($env:AGENTDISK_DOWNLOAD_URL) { $base = $env:AGENTDISK_DOWNLOAD_URL.TrimEnd("/") }
  elseif ($env:AGENTDISK_VERSION) { $base = "$repo/releases/download/v" + $env:AGENTDISK_VERSION.TrimStart("v") }
  else { $base = "$repo/releases/latest/download" }

  $tmp = Join-Path ([IO.Path]::GetTempPath()) ("agentdisk-" + [Guid]::NewGuid())
  New-Item -ItemType Directory $tmp | Out-Null
  try {
    $sums = Join-Path $tmp "sums.txt"
    Invoke-WebRequest -UseBasicParsing "$base/SHA256SUMS.txt" -OutFile $sums
    # The x64 build also runs on Windows on ARM.
    $match = Select-String -Path $sums -Pattern '^([0-9a-f]{64}) [ *](agentdisk-v[0-9A-Za-z.+-]+-x86_64-pc-windows-msvc)\.zip$' | Select-Object -First 1
    if (-not $match) { throw "this release has no binary for Windows; see $repo#install" }
    $want = $match.Matches[0].Groups[1].Value
    $name = $match.Matches[0].Groups[2].Value

    $zip = Join-Path $tmp "agentdisk.zip"
    Invoke-WebRequest -UseBasicParsing "$base/$name.zip" -OutFile $zip
    $got = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    if ($got -ne $want) { throw "checksum of $name.zip is wrong (expected $want, got $got); nothing was installed" }
    Expand-Archive $zip -DestinationPath $tmp
    $exe = Join-Path $tmp "$name\agentdisk.exe"
    $version = & $exe --version
    if ($LASTEXITCODE -ne 0) { throw "the downloaded binary does not run on this system" }

    $dir = $env:AGENTDISK_INSTALL_DIR
    if (-not $dir) { $dir = Join-Path $env:LOCALAPPDATA "Programs\agentdisk" }
    New-Item -ItemType Directory -Force $dir | Out-Null
    try { Copy-Item $exe (Join-Path $dir "agentdisk.exe") -Force }
    catch { throw "cannot replace $dir\agentdisk.exe; close the agents that use agentdisk and try again ($_)" }

    if (-not $env:AGENTDISK_INSTALL_DIR) {
      # Through the registry, so entries like %USERPROFILE%\bin stay as they are written.
      $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("Environment", $true)
      $user = [string]$key.GetValue("Path", "", "DoNotExpandEnvironmentNames")
      if (($user -split ";") -notcontains $dir) {
        $key.SetValue("Path", (@($user.TrimEnd(";"), $dir) | Where-Object { $_ }) -join ";", "ExpandString")
        # Setting any variable tells running programs, such as Explorer, that the environment changed.
        [Environment]::SetEnvironmentVariable("AGENTDISK_INSTALL_DIR", $null, "User")
        Write-Host "Added $dir to your user PATH; open a new terminal to use it."
      }
      $key.Close()
      if (($env:Path -split ";") -notcontains $dir) { $env:Path += ";$dir" }
    }
    Write-Host "Installed $version in $dir\agentdisk.exe" -ForegroundColor Green
    Write-Host "Next: agentdisk scan -p <projects folder>    Connect your agent: $repo/blob/main/docs/clients.md"
  } finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
}

Install-Agentdisk $(if ($PSScriptRoot) { Split-Path $PSScriptRoot -Parent })
