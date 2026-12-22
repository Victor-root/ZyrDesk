; ZyrDesk installer for Windows.
;
; Lays the product down, or a newer one over it, and takes it away again
; leaving nothing behind. It is also what an update runs, silently: there
; is one way to put files in place, tried at every installation.
;
; Build: makensis -DVERSION=<version> zyrdesk-setup.nsi
; Options: /S for silent.

Unicode true
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "0.1.0"
!endif
!ifndef BIN_DIR
  !define BIN_DIR "..\..\target\release"
!endif

!define PRODUCT "ZyrDesk"
!define PUBLISHER "ZyrDesk"
!define SITE "https://github.com/Victor-root/ZyrDesk"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"

Name "${PRODUCT}"
OutFile "${PRODUCT}-Setup-${VERSION}.exe"
InstallDir "$PROGRAMFILES64\${PRODUCT}"
RequestExecutionLevel admin
ShowInstDetails show
ShowUnInstDetails show

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "${PRODUCT} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GPLv3"

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define MUI_ICON "..\brand\zyrdesk.ico"
!define MUI_UNICON "..\brand\zyrdesk.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "$(OpenIt)"
!define MUI_FINISHPAGE_RUN_FUNCTION OpenTheWindow
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "French"

LangString OpenIt ${LANG_ENGLISH} "Open ZyrDesk"
LangString OpenIt ${LANG_FRENCH} "Ouvrir ZyrDesk"
LangString Stopping ${LANG_ENGLISH} "Closing ZyrDesk..."
LangString Stopping ${LANG_FRENCH} "Fermeture de ZyrDesk..."
LangString Registering ${LANG_ENGLISH} "Setting up the ZyrDesk service..."
LangString Registering ${LANG_FRENCH} "Mise en place du service ZyrDesk..."
LangString Removing ${LANG_ENGLISH} "Removing the ZyrDesk service..."
LangString Removing ${LANG_FRENCH} "Retrait du service ZyrDesk..."
LangString MovingIn ${LANG_ENGLISH} "Taking over the settings of the previous ZyrDesk..."
LangString MovingIn ${LANG_FRENCH} "Reprise des réglages du ZyrDesk précédent..."
LangString NotReplaced ${LANG_ENGLISH} "A file could not be replaced:"
LangString NotReplaced ${LANG_FRENCH} "Un fichier n'a pas pu être remplacé :"
LangString NotMovedIn ${LANG_ENGLISH} "The settings of the previous ZyrDesk could not be taken over. Nothing was changed there. Installation stops here, so that this computer is not taken for a new one."
LangString NotMovedIn ${LANG_FRENCH} "Les réglages du ZyrDesk précédent n'ont pas pu être repris. Rien n'y a été changé. L'installation s'arrête là, pour que cet ordinateur ne soit pas pris pour un nouveau."
LangString NotRegistered ${LANG_ENGLISH} "ZyrDesk is installed, but its service could not be set up. Open ZyrDesk: its home page offers to repair it."
LangString NotRegistered ${LANG_FRENCH} "ZyrDesk est installé, mais son service n'a pas pu être mis en place. Ouvrez ZyrDesk : sa page d'accueil propose de le réparer."
LangString DeleteData ${LANG_ENGLISH} "Also delete the data of ZyrDesk (settings, account, journals)?"
LangString DeleteData ${LANG_FRENCH} "Supprimer aussi les données de ZyrDesk (réglages, compte, journaux) ?"
LangString DataKept ${LANG_ENGLISH} "Data kept in"
LangString DataKept ${LANG_FRENCH} "Données conservées dans"

; The product keeps its data in a "data" subfolder of its own folder:
; uninstalling has only one place to clean.
!define DATA_DIR "$INSTDIR\data"

; The virtual screen: its signed files, and the place they are put. The
; destination must stay equal to what paths::virtual_screen_driver_dir()
; returns in crates/zyr-proto/src/paths.rs, which looks next to the
; program: NSIS cannot read Rust code.
!ifndef SCREEN_DIR
  !define SCREEN_DIR "..\..\vendor\ecran-virtuel"
!endif
!define SCREEN_DRIVER_DIR "$INSTDIR\vendor\ecran-virtuel"

; FFmpeg, which the engine loads when it starts, on either side of a
; session. The destination must stay equal to what paths::ffmpeg_dir()
; returns in crates/zyr-proto/src/paths.rs, and the file names to what
; crates/zyr-codec/src/library.rs opens: NSIS cannot read Rust code.
!ifndef FFMPEG_DIR
  !define FFMPEG_DIR "..\..\vendor\ffmpeg"
!endif
!define FFMPEG_LIBRARY_DIR "$INSTDIR\vendor\ffmpeg"

; Where an update is brought down before it is run. Must stay equal to
; paths::updates_dir() in crates/zyr-proto/src/paths.rs.
!define UPDATES_DIR "$INSTDIR\update"

; Who may write in the data, by the names Windows gives them in every
; language: everyone who signs in here, the system, the administrators.
!define USERS "*S-1-5-32-545"
!define SYSTEM "*S-1-5-18"
!define ADMINISTRATORS "*S-1-5-32-544"

; Puts one file in $OUTDIR over the one that is there.
;
; That one is renamed rather than written over: Windows lets a program
; still running be renamed, never replaced. Should the new one not go in,
; the old one takes its name back, and what was installed still works.
!macro Put SOURCE NAME
  Delete "$OUTDIR\${NAME}.old"
  Rename "$OUTDIR\${NAME}" "$OUTDIR\${NAME}.old"
  ClearErrors
  File "/oname=${NAME}" "${SOURCE}\${NAME}"
  ${If} ${Errors}
    Delete "$OUTDIR\${NAME}"
    Rename "$OUTDIR\${NAME}.old" "$OUTDIR\${NAME}"
    DetailPrint "$(NotReplaced) $OUTDIR\${NAME}"
    MessageBox MB_OK|MB_ICONSTOP "$(NotReplaced)$\n$OUTDIR\${NAME}" /SD IDOK
    ; What was stopped starts again, on what is there.
    nsExec::ExecToLog '"$PLUGINSDIR\zyrdeskd.exe" start'
    Pop $0
    SetErrorLevel 2
    Quit
  ${EndIf}
  ; Still in use, it stays under that name until the next time.
  Delete "$OUTDIR\${NAME}.old"
!macroend

; Started as the person at the screen and not as the administrator this
; installer runs as: a window with more rights than the desktop around it
; takes nothing dropped on it, and no other program may speak to it.
Function OpenTheWindow
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\ZyrDesk.exe"'
FunctionEnd

; Over the copy already installed, wherever it was put: read here and not
; by InstallDirRegKey, which only looks where 32-bit programs are written
; down. A folder named on the command line (/D=) wins.
Function .onInit
  SetRegView 64
  ReadRegStr $0 HKLM "Software\${PRODUCT}" "InstallDir"
  ${If} $0 != ""
  ${AndIf} $INSTDIR == "$PROGRAMFILES64\${PRODUCT}"
    StrCpy $INSTDIR $0
  ${EndIf}
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

Section "ZyrDesk" SEC_MAIN
  SectionIn RO

  ; What is running holds its own files: the service first, which ends its
  ; engines and gives the screen back, whichever copy of ZyrDesk it is of;
  ; then the window, which has nothing to put away.
  DetailPrint "$(Stopping)"
  InitPluginsDir
  File "/oname=$PLUGINSDIR\zyrdeskd.exe" "${BIN_DIR}\zyrdeskd.exe"
  nsExec::ExecToLog '"$PLUGINSDIR\zyrdeskd.exe" stop'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM ZyrDesk.exe'
  Pop $0

  SetOutPath "$INSTDIR"
  !insertmacro Put "${BIN_DIR}" "zyrdeskd.exe"
  !insertmacro Put "${BIN_DIR}" "zyr-cli.exe"
  !insertmacro Put "${BIN_DIR}" "ZyrDesk.exe"
  !insertmacro Put "..\.." "LICENSE"

  ; The virtual screen travels with the product: nothing to download,
  ; nothing to install separately. Its files are signed as a whole, so
  ; they are put down as they are, neither renamed nor touched.
  ;
  ; It is the service that then installs them into Windows, when it
  ; registers, because it is the one that knows what it does with them and
  ; the one that knows how to remove them. Its MIT licence travels with
  ; it: it requires keeping its copyright notice in any redistribution.
  SetOutPath "${SCREEN_DRIVER_DIR}"
  !insertmacro Put "${SCREEN_DIR}" "MttVDD.inf"
  !insertmacro Put "${SCREEN_DIR}" "MttVDD.cat"
  !insertmacro Put "${SCREEN_DIR}" "MttVDD.dll"
  !insertmacro Put "${SCREEN_DIR}" "LICENSE"

  ; FFmpeg travels with the product too, and its licences with it: the GPL
  ; and the notices of what it is built from ask for their text to
  ; accompany it.
  SetOutPath "${FFMPEG_LIBRARY_DIR}"
  !insertmacro Put "${FFMPEG_DIR}" "avcodec-63.dll"
  !insertmacro Put "${FFMPEG_DIR}" "avutil-61.dll"
  !insertmacro Put "${FFMPEG_DIR}" "swresample-7.dll"
  SetOutPath "${FFMPEG_LIBRARY_DIR}\licenses"
  File "${FFMPEG_DIR}\licenses\*"
  SetOutPath "$INSTDIR"

  ; The window runs with the rights of whoever is signed in and keeps its
  ; settings here, where Windows lets only administrators write. The
  ; private key of this computer is for the service alone.
  CreateDirectory "${DATA_DIR}\identity"
  nsExec::ExecToLog 'icacls "${DATA_DIR}" /grant ${USERS}:(OI)(CI)M'
  Pop $0
  nsExec::ExecToLog 'icacls "${DATA_DIR}\identity" /inheritance:r \
    /grant:r ${SYSTEM}:(OI)(CI)F ${ADMINISTRATORS}:(OI)(CI)F'
  Pop $0

  ; Before the service is registered: until then Windows still says where
  ; the copy it starts is.
  DetailPrint "$(MovingIn)"
  nsExec::ExecToLog '"$INSTDIR\zyrdeskd.exe" move-in'
  Pop $0
  ${If} $0 <> 0
    MessageBox MB_OK|MB_ICONSTOP "$(NotMovedIn)" /SD IDOK
    nsExec::ExecToLog '"$INSTDIR\zyrdeskd.exe" start'
    Pop $0
    SetErrorLevel 3
    Quit
  ${EndIf}

  ; The service registers itself, opens the firewall for itself and starts:
  ; the installer needs to know neither its name nor its ports.
  DetailPrint "$(Registering)"
  nsExec::ExecToLog '"$INSTDIR\zyrdeskd.exe" setup'
  Pop $0
  ${If} $0 <> 0
    SetErrorLevel 4
    MessageBox MB_OK|MB_ICONEXCLAMATION "$(NotRegistered)" /SD IDOK
  ${EndIf}

  ; Once, at the first installation: a shortcut somebody deleted does not
  ; come back with every update.
  SetShellVarContext all
  ReadRegStr $1 HKLM "Software\${PRODUCT}" "Version"
  ${If} $1 == ""
    CreateShortcut "$SMPROGRAMS\${PRODUCT}.lnk" "$INSTDIR\ZyrDesk.exe"
    CreateShortcut "$DESKTOP\${PRODUCT}.lnk" "$INSTDIR\ZyrDesk.exe"
  ${EndIf}

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  WriteRegStr HKLM "Software\${PRODUCT}" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\${PRODUCT}" "Version" "${VERSION}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\ZyrDesk.exe"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "URLInfoAbout" "${SITE}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKLM "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoRepair" 1

  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Uninstall"
  ; The service holds the program file while it runs: it is stopped and
  ; removed before anything else is touched, with its firewall rules and
  ; the virtual screen.
  DetailPrint "$(Removing)"
  nsExec::ExecToLog '"$INSTDIR\zyrdeskd.exe" uninstall'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM ZyrDesk.exe'
  Pop $0

  ; The data is only deleted if the user asks for it. In silent mode, it
  ; is kept.
  MessageBox MB_YESNO|MB_ICONQUESTION "$(DeleteData)" /SD IDNO IDNO keep_data
  RMDir /r "${DATA_DIR}"
  Goto data_handled
  keep_data:
  DetailPrint "$(DataKept) ${DATA_DIR}"
  data_handled:

  ; They are not the user's data, so they go in every case.
  RMDir /r "${SCREEN_DRIVER_DIR}"
  RMDir /r "${FFMPEG_LIBRARY_DIR}"
  RMDir "$INSTDIR\vendor"
  RMDir /r "${UPDATES_DIR}"

  Delete "$INSTDIR\ZyrDesk.exe"
  Delete "$INSTDIR\zyr-cli.exe"
  Delete "$INSTDIR\zyrdeskd.exe"
  Delete "$INSTDIR\*.old"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  SetShellVarContext all
  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  Delete "$DESKTOP\${PRODUCT}.lnk"
  ; What brings the window back when the person signs in: see AT_SIGN_IN in
  ; crates/zyr-launch/src/lib.rs.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCT}"

  DeleteRegKey HKLM "${UNINSTALL_KEY}"
  DeleteRegKey HKLM "Software\${PRODUCT}"
SectionEnd
