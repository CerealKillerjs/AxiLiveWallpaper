; Instalador de AXI Live Wallpaper. Se instala solo para el usuario actual, sin permisos de administrador.
; Se compila con build.sh, que define VERSION, SOURCE, OUTPUT, SIZE_KB y FILES.
Unicode true
Target amd64-unicode
!include MUI2.nsh
!include LogicLib.nsh
!include Sections.nsh

!define APP "AXI Live Wallpaper"
!define EXE "AxiLiveWallpaper.exe"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APP}"
OutFile "${OUTPUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\AxiLiveWallpaper"
InstallDirRegKey HKCU "${UNINST}" "InstallLocation"
SetCompressor /SOLID lzma
ManifestDPIAware true
BrandingText "${APP} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "${APP}"
VIAddVersionKey FileDescription "${APP}"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey LegalCopyright "CerealKillerjs"

!define MUI_ICON "../axi.ico"
!define MUI_UNICON "../axi.ico"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "$(FinishRun)"

!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "SpanishInternational"

!macro Text name english spanish
  LangString ${name} ${LANG_ENGLISH} "${english}"
  LangString ${name} ${LANG_SPANISH} "${spanish}"
  LangString ${name} ${LANG_SPANISHINTERNATIONAL} "${spanish}"
!macroend
!insertmacro Text StartupName "Start with Windows" "Iniciar con Windows"
!insertmacro Text StartupDesc "The wallpaper starts by itself when you sign in." "El fondo se pone solo al iniciar sesión."
!insertmacro Text DesktopName "Desktop shortcut" "Acceso directo en el escritorio"
!insertmacro Text DesktopDesc "Adds an icon to the desktop." "Añade un icono al escritorio."
!insertmacro Text AppDesc "The animated wallpaper and its control panel." "El fondo animado y su panel de control."
!insertmacro Text FinishRun "Open AXI Live Wallpaper now" "Abrir AXI Live Wallpaper ahora"
!insertmacro Text Need64 "AXI Live Wallpaper needs 64-bit Windows 10 or later." "AXI Live Wallpaper necesita Windows 10 o posterior de 64 bits."

Var WasRunning

; Cierra el programa si está abierto, porque Windows no deja sustituir archivos en uso.
!macro CloseApp
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM ${EXE}'
  Pop $0
  ${If} $0 == 0
    StrCpy $WasRunning 1
    Sleep 1000
  ${EndIf}
!macroend

; Lo que instalaba la 0.2 y ya no hace falta, incluida la caché de su navegador.
!macro RemoveOld
  Delete "$INSTDIR\AxiLiveWallpaper.exe.config"
  Delete "$INSTDIR\Microsoft.Web.WebView2.Core.dll"
  Delete "$INSTDIR\Microsoft.Web.WebView2.WinForms.dll"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\WebView2-LICENSE.txt"
  Delete "$INSTDIR\WebView2-NOTICE.txt"
  Delete "$INSTDIR\content\index.html"
  Delete "$INSTDIR\content\intro.js"
  Delete "$INSTDIR\content\wallpaper.css"
  Delete "$INSTDIR\content\wallpaper.js"
  Delete "$INSTDIR\content\wave-params-ps3.json"
  Delete "$INSTDIR\content\xmb\clock.js"
  Delete "$INSTDIR\content\xmb\evaluate.js"
  Delete "$INSTDIR\content\xmb\parse.js"
  Delete "$INSTDIR\content\xmb\particle-field.js"
  Delete "$INSTDIR\content\xmb\renderer.js"
  Delete "$INSTDIR\content\xmb\shaders.js"
  Delete "$INSTDIR\content\xmb\spline-reverse.js"
  Delete "$INSTDIR\content\xmb\types.js"
  RMDir "$INSTDIR\content\xmb"
  RMDir "$INSTDIR\content"
  RMDir /r "$LOCALAPPDATA\AxiLiveWallpaper\WebView2"
!macroend

Section "${APP}" SecApp
  SectionIn RO
  !insertmacro CloseApp
  !insertmacro RemoveOld
  SetOutPath "$INSTDIR"
  File /r "${SOURCE}/*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "CerealKillerjs"
  WriteRegStr HKCU "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINST}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST}" "EstimatedSize" ${SIZE_KB}
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
SectionEnd

; Es el mismo valor que cambia el interruptor "Inicio de Windows" del programa.
Section "$(StartupName)" SecStartup
  WriteRegStr HKCU "${RUN}" "${APP}" '"$INSTDIR\${EXE}" --tray'
SectionEnd

Section /o "$(DesktopName)" SecDesktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\${EXE}"
SectionEnd

Section "-Final"
  ${IfNot} ${SectionIsSelected} ${SecStartup}
    DeleteRegValue HKCU "${RUN}" "${APP}"
  ${EndIf}
  ; Una actualización silenciosa deja el fondo como estaba: si se veía, vuelve a verse.
  ${If} ${Silent}
  ${AndIf} $WasRunning == 1
    Exec '"$INSTDIR\${EXE}" --tray'
  ${EndIf}
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "$(AppDesc)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecStartup} "$(StartupDesc)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "$(DesktopDesc)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function .onInit
  ReadEnvStr $0 "PROCESSOR_ARCHITECTURE"
  ${If} $0 == "x86"
    MessageBox MB_ICONSTOP "$(Need64)" /SD IDOK
    Abort
  ${EndIf}
  ; Al actualizar se respeta lo que el usuario tuviera elegido.
  ReadRegStr $0 HKCU "${UNINST}" "InstallLocation"
  ${If} $0 != ""
    ReadRegStr $1 HKCU "${RUN}" "${APP}"
    ${If} $1 == ""
      !insertmacro UnselectSection ${SecStartup}
    ${EndIf}
  ${EndIf}
FunctionEnd

Section "Uninstall"
  !insertmacro CloseApp
  ; Se borra archivo por archivo para no tocar nada que el usuario haya guardado en la carpeta.
  !include "${FILES}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegValue HKCU "${RUN}" "${APP}"
  DeleteRegKey HKCU "${UNINST}"
SectionEnd
