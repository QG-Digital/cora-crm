@echo off
chcp 65001 >nul
setlocal EnableExtensions
title CORA CRM - compilar
cd /d "%~dp0"
echo.
echo  ============================================================
echo   CORA CRM - compila o programa a partir do codigo
echo   Instala o que faltar (Rust, Build Tools da Microsoft, Perl)
echo   e gera o arquivo CORA-CRM.exe na pasta "pronto".
echo  ============================================================
echo.
if not exist "Cargo.toml" (
  echo  Este arquivo precisa estar na pasta do codigo, junto com o Cargo.toml.
  echo  Baixe o codigo em: Code ^> Download ZIP, extraia e rode de novo.
  goto erro
)

where winget >nul 2>&1
if errorlevel 1 (
  echo  Nao achei o "winget" ^(instalador de programas do Windows^).
  echo  Abra a Microsoft Store, procure "Instalador de Aplicativo", atualize e rode de novo.
  goto erro
)

rem ---------- 1. Rust ----------
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>&1
if errorlevel 1 (
  echo  [1/4] Instalando o Rust...
  winget install --id Rustlang.Rustup -e --silent --accept-package-agreements --accept-source-agreements
  set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
) else (
  echo  [1/4] Rust ja instalado.
)
where cargo >nul 2>&1 || (echo  O Rust nao ficou disponivel. Feche esta janela, abra de novo e rode outra vez. & goto erro)

rem ---------- 2. Build Tools (compilador C++ da Microsoft) ----------
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VSDIR="
if exist "%VSWHERE%" for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSDIR=%%i"
if not defined VSDIR (
  echo  [2/4] Instalando o compilador C++ da Microsoft ^(uns 3 GB, pode demorar^)...
  echo        Se o Windows pedir permissao, clique em Sim.
  winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  if exist "%VSWHERE%" for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSDIR=%%i"
) else (
  echo  [2/4] Compilador C++ ja instalado.
)
if not defined VSDIR (echo  O compilador C++ nao foi instalado. Reinicie o PC e rode de novo. & goto erro)
call "%VSDIR%\VC\Auxiliary\Build\vcvars64.bat" >nul

rem ---------- 3. Perl (usado para compilar a criptografia do banco) ----------
set "PATH=%PATH%;C:\Strawberry\perl\bin;C:\Strawberry\c\bin"
where perl >nul 2>&1
if errorlevel 1 (
  echo  [3/4] Instalando o Perl...
  winget install --id StrawberryPerl.StrawberryPerl -e --silent --accept-package-agreements --accept-source-agreements
) else (
  echo  [3/4] Perl ja instalado.
)
where perl >nul 2>&1 || (echo  O Perl nao ficou disponivel. Feche esta janela, abra de novo e rode outra vez. & goto erro)

rem ---------- 4. Compilar ----------
echo  [4/4] Compilando. Na primeira vez demora de 20 a 40 minutos; deixe a janela aberta.
echo        Muito texto vai passar na tela: e normal, inclusive avisos ^(warning^).
echo.
cargo build --release
if errorlevel 1 (
  echo.
  echo  A compilacao falhou. Role a tela pra cima e procure a primeira linha com "error".
  goto erro
)
if not exist pronto mkdir pronto
copy /y "target\release\zapfast.exe" "pronto\CORA-CRM.exe" >nul
echo.
echo  ============================================================
echo   PRONTO! O programa esta em: %~dp0pronto\CORA-CRM.exe
echo  ============================================================
start "" explorer "%~dp0pronto"
pause
exit /b 0

:erro
echo.
pause
exit /b 1
