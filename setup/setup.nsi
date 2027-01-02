; Installer of ListaUI for one user, without administrator rights.
; Build: makensis -DVERSION=0.0.4 -DEXE=path\to\ListaUI.exe setup.nsi
; The bar runs it with /S to update itself.

Target amd64-unicode
!include "MUI2.nsh"

!define NAME "ListaUI"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${NAME}"
OutFile "ListaUI-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "CompanyName" "InnoXx"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Instalace ${NAME}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GPL-3.0"

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\ListaUI.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Czech"
LangString RUNNING ${LANG_ENGLISH} "ListaUI is still running. Quit it and try again."
LangString RUNNING ${LANG_CZECH} "ListaUI stále běží. Ukonči ji a zkus to znovu."

; Lets a running bar quit by itself, so that it returns the Windows taskbar.
!macro CloseBar
  FindWindow $0 "ListaBar"
  ${If} $0 <> 0
    SendMessage $0 ${WM_CLOSE} 0 0
  ${EndIf}
  ; The file stays locked until the program ends.
  ${If} ${FileExists} "$INSTDIR\ListaUI.exe"
    StrCpy $1 0
    ${Do}
      ClearErrors
      Delete "$INSTDIR\ListaUI.exe"
      ${IfNot} ${Errors}
        ${ExitDo}
      ${EndIf}
      IntOp $1 $1 + 1
      ${If} $1 > 50
        MessageBox MB_ICONSTOP "$(RUNNING)" /SD IDOK
        Abort
      ${EndIf}
      Sleep 200
    ${Loop}
  ${EndIf}
!macroend

Section
  !insertmacro CloseBar
  SetOutPath "$INSTDIR"
  File "/oname=ListaUI.exe" "${EXE}"
  File "..\LICENSE"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\ListaUI.exe"

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\ListaUI.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "InnoXx1k"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  ${If} ${Silent}
    ; An update: the user's choice about starting with Windows stays.
    Exec '"$INSTDIR\ListaUI.exe"'
  ${Else}
    WriteRegStr HKCU "${RUN_KEY}" "${NAME}" '"$INSTDIR\ListaUI.exe"'
  ${EndIf}
SectionEnd

; Settings and to-dos in $APPDATA\ListaUI stay for the next installation.
Section "Uninstall"
  !insertmacro CloseBar
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegValue HKCU "${RUN_KEY}" "${NAME}"
  DeleteRegKey HKCU "Software\Classes\DesktopBackground\Shell\${NAME}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
