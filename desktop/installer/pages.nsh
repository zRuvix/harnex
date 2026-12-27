; What the installer asks and says.

Var WantsDesktop
Var WantsStart
Var DesktopBox
Var StartBox
Var PlaceText
Var InstallWord
Var Quiet

!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"

; 1. Everything there is to decide, on one page
Function PageStart
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  ; Whoever has Harnex already finds the choices as they are.
  StrCpy $InstallWord "$(install)"
  StrCpy $WantsDesktop 1
  StrCpy $WantsStart 0
  ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
  ${If} $ExistingVersion != ""
    StrCpy $InstallWord "$(update)"
    ${If} $ExistingVersion == "${VERSION}"
      StrCpy $InstallWord "$(again)"
    ${EndIf}
    ${IfNot} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
      StrCpy $WantsDesktop 0
    ${EndIf}
    ReadRegStr $0 HKCU "${RUN_KEY}" "${PRODUCTNAME}"
    ${If} $0 != ""
      StrCpy $WantsStart 1
    ${EndIf}
  ${EndIf}

  !insertmacro Page "" start
  !insertmacro Words ${LEFT} 126 370 100 $HeadFont ${SOFT} "$(claimSoft)"
  !insertmacro Words ${LEFT} 226 370 100 $HeadFont ${INK} "$(claim)"
  !insertmacro Choice "" 356 "$(wantsDesktop)" $DesktopBox TurnDesktop
  !insertmacro Choice "" 386 "$(wantsStart)" $StartBox TurnStart
  !insertmacro ShowChoice $DesktopBox $WantsDesktop
  !insertmacro ShowChoice $StartBox $WantsStart
  !insertmacro MainKey "" 428 "$InstallWord"
  !insertmacro At ${LEFT} 490 284 18
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_KEEP_AMPERSAND}|${SS_SHORT_PATH} 0 $X $Y $W $H "$INSTDIR"
  Pop $PlaceText
  SendMessage $PlaceText ${WM_SETFONT} $SmallFont 1
  SetCtlColors $PlaceText ${SOFT} ${BLACK}
  !insertmacro Press 340 490 56 18 $SmallFont ${INK} "$(change)" ChangePlace
  nsDialogs::Show
FunctionEnd

Function TurnDesktop
  Pop $Made
  IntOp $WantsDesktop 1 - $WantsDesktop
  !insertmacro ShowChoice $DesktopBox $WantsDesktop
FunctionEnd
Function TurnStart
  Pop $Made
  IntOp $WantsStart 1 - $WantsStart
  !insertmacro ShowChoice $StartBox $WantsStart
FunctionEnd

Function ChangePlace
  Pop $Made
  nsDialogs::SelectFolderDialog "$(whereTo)" "$INSTDIR"
  Pop $Made
  ${If} $Made == error
    Return
  ${EndIf}
  ; It gets a folder of its own.
  ${GetFileName} "$Made" $0
  ${If} $0 != "${PRODUCTNAME}"
    ${GetParent} "$Made\x" $Made
    StrCpy $Made "$Made\${PRODUCTNAME}"
  ${EndIf}
  ; Not every folder may be written to, and the time to say so is now.
  ClearErrors
  StrCpy $1 0
  ${IfNot} ${FileExists} "$Made\*.*"
    StrCpy $1 1
  ${EndIf}
  CreateDirectory "$Made"
  GetTempFileName $0 "$Made"
  ${If} ${Errors}
    MessageBox MB_ICONEXCLAMATION "$(notThere)"
    Return
  ${EndIf}
  Delete $0
  ${If} $1 = 1
    RMDir "$Made"
  ${EndIf}
  StrCpy $INSTDIR $Made
  ${NSD_SetText} $PlaceText $INSTDIR
FunctionEnd

Function PageStartLeave
  ${NSD_KillTimer} Hover
  ; One that came as an .msi has to go first, or there would be two.
  Call FindWixInstall
  ${If} $WixSearchResult != ""
    StrCpy $WixUninstallKey $WixSearchResult
    Call PageLeaveReinstall
  ${EndIf}
FunctionEnd

; 3. It is there
Function PageReady
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  !insertmacro Page "" ready
  !insertmacro Words ${LEFT} 148 370 110 $HeadFont ${INK} "$(ready)"
  !insertmacro Words ${LEFT} 268 330 70 $TextFont ${SOFT} "$(readyMore)"
  !insertmacro MainKey "" 428 "$(open)"
  !insertmacro Press ${LEFT} 490 100 18 $SmallFont ${SOFT} "$(notNow)" LeaveQuietly
  nsDialogs::Show
FunctionEnd
Function LeaveQuietly
  Pop $Made
  StrCpy $Quiet 1
  SendMessage $HWNDPARENT ${NEXT_PAGE} 1 0
FunctionEnd
Function PageReadyLeave
  ${NSD_KillTimer} Hover
  ${If} $Quiet <> 1
    nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
  ${EndIf}
FunctionEnd

Function .onInstFailed
  ${NSD_SetText} $Headline "$(failed)"
FunctionEnd

; The uninstaller
Var DeleteAppDataCheckboxState
Var DataBox

Function un.PageStart
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  ${IfThen} $DeleteAppDataCheckboxState <> 1 ${|} StrCpy $DeleteAppDataCheckboxState 0 ${|}
  !insertmacro Page "un." gone
  !insertmacro Words ${LEFT} 148 370 110 $HeadFont ${INK} "$(removeAsk)"
  !insertmacro Words ${LEFT} 268 370 70 $TextFont ${SOFT} "$(removeMore)"
  !insertmacro Choice "un." 386 "$(removeData)" $DataBox un.TurnData
  !insertmacro ShowChoice $DataBox $DeleteAppDataCheckboxState
  !insertmacro MainKey "un." 428 "$(remove)"
  nsDialogs::Show
FunctionEnd
Function un.TurnData
  Pop $Made
  IntOp $DeleteAppDataCheckboxState 1 - $DeleteAppDataCheckboxState
  !insertmacro ShowChoice $DataBox $DeleteAppDataCheckboxState
FunctionEnd
Function un.PageLeave
  ${NSD_KillTimer} un.Hover
FunctionEnd
Function un.PageGone
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  !insertmacro Page "un." gone
  !insertmacro Words ${LEFT} 148 370 110 $HeadFont ${INK} "$(gone)"
  !insertmacro MainKey "un." 428 "$(close)"
  nsDialogs::Show
FunctionEnd
Function un.onUninstFailed
  ${NSD_SetText} $Headline "$(notRemoved)"
FunctionEnd
