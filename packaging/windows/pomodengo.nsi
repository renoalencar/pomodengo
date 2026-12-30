; Instalador do Pomodengo (NSIS). Instala por usuário, sem pedir administrador.
;   makensis -DVERSION=2.0.0 -DEXE=<caminho do pomodengo.exe> -DOUT=<instalador.exe> pomodengo.nsi
Unicode true
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "LogicLib.nsh"
Name "Pomodengo"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Pomodengo"
InstallDirRegKey HKCU "Software\Pomodengo" "InstallDir"
RequestExecutionLevel user
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Pomodengo"
VIAddVersionKey "FileDescription" "Instalador do Pomodengo"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Licença MIT"
!define MUI_ICON "..\..\assets\icons\icon.ico"
!define MUI_UNICON "..\..\assets\icons\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\pomodengo.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"
!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\Pomodengo"

Section
  ; se já estiver aberto, pede para fechar gravando o tempo pendente
  ${If} ${FileExists} "$INSTDIR\pomodengo.exe"
    ExecWait '"$INSTDIR\pomodengo.exe" --sair'
    Sleep 1500
  ${EndIf}
  SetOutPath "$INSTDIR"
  File "/oname=pomodengo.exe" "${EXE}"
  Delete "$INSTDIR\WebView2Loader.dll" ; sobra das versões 1.x
  File "..\..\LICENSE"
  File "..\..\THIRD_PARTY.md"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Pomodengo.lnk" "$INSTDIR\pomodengo.exe"
  WriteRegStr HKCU "Software\Pomodengo" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UN}" "DisplayName" "Pomodengo"
  WriteRegStr HKCU "${UN}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UN}" "DisplayIcon" "$INSTDIR\pomodengo.exe"
  WriteRegStr HKCU "${UN}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
  WriteRegDWORD HKCU "${UN}" "NoModify" 1
  WriteRegDWORD HKCU "${UN}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  ExecWait '"$INSTDIR\pomodengo.exe" --sair'
  Sleep 1500
  Delete "$INSTDIR\pomodengo.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD_PARTY.md"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Pomodengo.lnk"
  DeleteRegKey HKCU "${UN}"
  DeleteRegKey HKCU "Software\Pomodengo"
  ; o histórico em %APPDATA%\pomodengo fica, de propósito
SectionEnd
