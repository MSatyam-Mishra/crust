@echo off
rem The Crust command. Put this folder on your PATH:
rem
rem   setx PATH "%PATH%;C:\path\to\crust\bin"
rem
rem It brings its own Rust if the machine has none, builds the `crust` tool the
rem first time it is asked for, and then gets out of the way.
setlocal enabledelayedexpansion

set "SDK=%~dp0.."
for %%I in ("%SDK%") do set "SDK=%%~fI"
set "CACHE=%SDK%\bin\cache"
set "RUST=%CACHE%\rust"
rem The version the SDK installs for itself; see crates\crust_cli\src\toolchain.rs.
set "PINNED=1.98.1"

rem --- the Rust everything else is built with -------------------------------
if exist "%RUST%\cargo\bin\cargo.exe" (
    set "RUSTUP_HOME=%RUST%\rustup"
    set "CARGO_HOME=%RUST%\cargo"
    set "CARGO=%RUST%\cargo\bin\cargo.exe"
) else (
    where cargo >nul 2>&1
    if !errorlevel! == 0 (
        set "CARGO=cargo"
    ) else (
        echo Crust needs Rust to build with, and this machine has none.
        echo Installing Rust %PINNED% into %RUST%.
        if not exist "%RUST%" mkdir "%RUST%"
        set "TRIPLE=x86_64-pc-windows-msvc"
        if /i "%PROCESSOR_ARCHITECTURE%" == "ARM64" set "TRIPLE=aarch64-pc-windows-msvc"
        powershell -NoProfile -Command "$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -Uri ('https://static.rust-lang.org/rustup/dist/' + $env:TRIPLE + '/rustup-init.exe') -OutFile '%RUST%\rustup-init.exe'"
        if not exist "%RUST%\rustup-init.exe" goto :failed
        set "RUSTUP_HOME=%RUST%\rustup"
        set "CARGO_HOME=%RUST%\cargo"
        "%RUST%\rustup-init.exe" -y --no-modify-path --profile minimal --default-toolchain %PINNED% --component clippy --component rustfmt
        if not exist "%RUST%\cargo\bin\cargo.exe" goto :failed
        set "CARGO=%RUST%\cargo\bin\cargo.exe"
    )
)

rem --- the tool itself ------------------------------------------------------
set "CLI=%CACHE%\crust.exe"
rem Built again when the SDK's own sources are newer than it.
set "REBUILD=1"
for /f %%R in ('powershell -NoProfile -ExecutionPolicy Bypass -File "%SDK%\bin\internal\needs_build.ps1" -Cli "%CLI%" -Sources "%SDK%\crates"') do set "REBUILD=%%R"
if "%REBUILD%" == "1" (
    echo Building the crust tool...
    "%CARGO%" build --release --manifest-path "%SDK%\Cargo.toml" -p crust_cli
    if not exist "%SDK%\target\release\crust.exe" goto :failed
    if not exist "%CACHE%" mkdir "%CACHE%"
    copy /y "%SDK%\target\release\crust.exe" "%CLI%" >nul
)

if not defined CRUST_SDK set "CRUST_SDK=%SDK%\crates\crust"
"%CLI%" %*
exit /b %errorlevel%

:failed
echo Crust could not get itself ready.
exit /b 1
