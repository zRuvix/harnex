; How the installer looks: one black window as in the app, with its font and its orange. NSIS brings
; grey pages, so its own keys are put out of sight and every page draws itself.
; Everything is there twice, because the uninstaller only knows functions that begin with `un.`.

!define WINDOW_W 920
!define WINDOW_H 540
!define LEFT 48
!define COLUMN 344

!define BLACK 000000
!define INK FFFFFF
!define SOFT A6A6A6
!define ACCENT F0461F
!define ACCENT_OVER FF6A45

!define SS_KEEP_AMPERSAND 0x80
!define SS_SHORT_PATH 0x8000
!define NEXT_PAGE 0x408

Var Dpi
Var Dialog
Var TextFont
Var SmallFont
Var HeadFont
Var KeyFont
; What the next thing is made with, and what came of it
Var X
Var Y
Var W
Var H
Var Made
Var Bitmap
; The orange key: its shape, its words, and its two colours
Var Key
Var KeyText
Var KeyPlain
Var KeyOver
Var KeyIsOver
Var BoxOn
Var BoxOff

!macro Px out value
  IntOp ${out} ${value} * $Dpi
  IntOp ${out} ${out} / 96
!macroend

!macro At x y w h
  !insertmacro Px $X ${x}
  !insertmacro Px $Y ${y}
  !insertmacro Px $W ${w}
  !insertmacro Px $H ${h}
!macroend

!macro Font out face size
  !insertmacro Px $H ${size}
  System::Call 'gdi32::CreateFontW(i -$H, i 0, i 0, i 0, i 400, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "${face}") p .s'
  Pop ${out}
!macroend

; A line of words that does nothing
!macro Words x y w h font colour text
  !insertmacro At ${x} ${y} ${w} ${h}
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_KEEP_AMPERSAND} 0 $X $Y $W $H "${text}"
  Pop $Made
  SendMessage $Made ${WM_SETFONT} ${font} 1
  SetCtlColors $Made ${colour} ${BLACK}
!macroend

; Words to press, also with the keyboard
!macro Press x y w h font colour text function
  !insertmacro At ${x} ${y} ${w} ${h}
  ${NSD_CreateLink} $X $Y $W $H "${text}"
  Pop $Made
  SendMessage $Made ${WM_SETFONT} ${font} 1
  SetCtlColors $Made ${colour} ${BLACK}
  ${NSD_OnClick} $Made ${function}
!macroend

; A picture from the ones that came along, as large as this screen needs it
!macro Load UN name w h out
  !insertmacro Px $W ${w}
  !insertmacro Px $H ${h}
  StrCpy $Bitmap ${name}
  Call ${UN}Load
  StrCpy ${out} $Bitmap
!macroend

!macro Picture UN name x y w h
  !insertmacro Load "${UN}" ${name} ${w} ${h} $Bitmap
  !insertmacro At ${x} ${y} ${w} ${h}
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_BITMAP}|${SS_NOTIFY} 0 $X $Y $W $H ""
  Pop $Made
  SendMessage $Made ${STM_SETIMAGE} ${IMAGE_BITMAP} $Bitmap
!macroend

!macro Page UN picture
  !insertmacro Blank "${UN}"
  !insertmacro Picture "${UN}" ${picture} 420 0 500 540
!macroend

; A page with nothing on it but the name
!macro Blank UN
  nsDialogs::Create 1018
  Pop $Dialog
  SetCtlColors $Dialog ${INK} ${BLACK}
  !insertmacro Picture "${UN}" logo ${LEFT} 44 40 40
  !insertmacro Words 100 53 200 28 $KeyFont ${INK} "${PRODUCTNAME}"
!macroend

; The orange key. The words lie on its shape and are what the keyboard finds.
!macro MainKey UN y text
  !insertmacro Load "${UN}" button ${COLUMN} 48 $KeyPlain
  !insertmacro Load "${UN}" button-over ${COLUMN} 48 $KeyOver
  StrCpy $KeyIsOver 0
  !insertmacro At ${LEFT} ${y} ${COLUMN} 48
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_BITMAP}|${SS_NOTIFY} 0 $X $Y $W $H ""
  Pop $Key
  SendMessage $Key ${STM_SETIMAGE} ${IMAGE_BITMAP} $KeyPlain
  ${NSD_OnClick} $Key ${UN}Next
  ; These words begin at the left whatever they are told, so they get no more room than they need.
  StrCpy $Made "${text}"
  Call ${UN}Measure
  IntOp $0 $X + $0
  IntOp $1 $Y + $1
  nsDialogs::CreateControl LINK ${__NSD_Link_STYLE} 0 $0 $1 $W $H "${text}"
  Pop $KeyText
  SendMessage $KeyText ${WM_SETFONT} $KeyFont 1
  SetCtlColors $KeyText ${BLACK} ${ACCENT}
  ${NSD_OnClick} $KeyText ${UN}Next
  System::Call 'user32::SetWindowPos(p $KeyText, p 0, i 0, i 0, i 0, i 0, i 0x13)'
  ${NSD_CreateTimer} ${UN}Hover 40
!macroend

; A box and what it stands for. Both can be pressed.
!macro Choice UN y text box function
  !insertmacro Picture "${UN}" off ${LEFT} ${y} 20 20
  StrCpy ${box} $Made
  ${NSD_OnClick} $Made ${function}
  !insertmacro Press 78 ${y} 300 20 $TextFont ${INK} "${text}" ${function}
!macroend
!macro ShowChoice box state
  ${If} ${state} = 1
    SendMessage ${box} ${STM_SETIMAGE} ${IMAGE_BITMAP} $BoxOn
  ${Else}
    SendMessage ${box} ${STM_SETIMAGE} ${IMAGE_BITMAP} $BoxOff
  ${EndIf}
!macroend

; A part of the page that NSIS makes
!macro Child style text out
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "${text}", i ${style}|0x54000000, i $X, i $Y, i $W, i $H, p $Dialog, p 0, p 0, p 0) p .s'
  Pop ${out}
!macroend

!macro LookFunctions UN
Function ${UN}Load
  Push $0
  Push $1
  Push $2
  System::Call 'gdiplus::GdipCreateBitmapFromFile(w "$PLUGINSDIR\$Bitmap.png", *p .r0)'
  System::Call 'gdiplus::GdipCreateBitmapFromScan0(i $W, i $H, i 0, i 0x26200A, p 0, *p .r1)'
  System::Call 'gdiplus::GdipGetImageGraphicsContext(p r1, *p .r2)'
  System::Call 'gdiplus::GdipGraphicsClear(p r2, i 0xFF000000)'
  System::Call 'gdiplus::GdipSetInterpolationMode(p r2, i 7)'
  System::Call 'gdiplus::GdipSetPixelOffsetMode(p r2, i 4)'
  System::Call 'gdiplus::GdipDrawImageRectI(p r2, p r0, i 0, i 0, i $W, i $H)'
  System::Call 'gdiplus::GdipDeleteGraphics(p r2)'
  System::Call 'gdiplus::GdipCreateHBITMAPFromBitmap(p r1, *p .s, i 0xFF000000)'
  Pop $Bitmap
  System::Call 'gdiplus::GdipDisposeImage(p r0)'
  System::Call 'gdiplus::GdipDisposeImage(p r1)'
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

; How large the words in $Made are in the font of the key, and in $0 and $1 where that is in its middle
Function ${UN}Measure
  Push $2
  Push $3
  Push $4
  System::Call 'user32::GetDC(p 0) p .r2'
  System::Call 'gdi32::SelectObject(p r2, p $KeyFont)'
  StrLen $4 $Made
  System::Call '*(i 0, i 0) p .r0'
  System::Call 'gdi32::GetTextExtentPoint32W(p r2, w "$Made", i r4, p r0)'
  System::Call '*$0(i .r3, i .r4)'
  System::Free $0
  System::Call 'user32::ReleaseDC(p 0, p r2)'
  IntOp $0 $W - $3
  IntOp $0 $0 / 2
  IntOp $1 $H - $4
  IntOp $1 $1 / 2
  ; A little more, or the last word goes to a line of its own
  IntOp $W $3 + 4
  StrCpy $H $4
  Pop $4
  Pop $3
  Pop $2
FunctionEnd

Function ${UN}Next
  Pop $Made
  SendMessage $HWNDPARENT ${NEXT_PAGE} 1 0
FunctionEnd

; The key gets lighter under the pointer.
Function ${UN}Hover
  Push $0
  Push $1
  Push $2
  System::Call 'user32::GetCursorPos(@ r0)'
  System::Call '*$0(i .r1, i .r2)'
  System::Call 'user32::WindowFromPoint(i r1, i r2) p .r0'
  StrCpy $1 0
  ${If} $0 = $Key
  ${OrIf} $0 = $KeyText
    StrCpy $1 1
  ${EndIf}
  ${If} $1 <> $KeyIsOver
    StrCpy $KeyIsOver $1
    ${If} $1 = 1
      SetCtlColors $KeyText ${BLACK} ${ACCENT_OVER}
      SendMessage $Key ${STM_SETIMAGE} ${IMAGE_BITMAP} $KeyOver
    ${Else}
      SetCtlColors $KeyText ${BLACK} ${ACCENT}
      SendMessage $Key ${STM_SETIMAGE} ${IMAGE_BITMAP} $KeyPlain
    ${EndIf}
    System::Call 'user32::InvalidateRect(p $KeyText, p 0, i 1)'
  ${EndIf}
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

Function ${UN}Look
  InitPluginsDir
  File "/oname=$PLUGINSDIR\text.ttf" "${TAURIDIR}\installer\fonts\HarnexText.ttf"
  File "/oname=$PLUGINSDIR\bold.ttf" "${TAURIDIR}\installer\fonts\HarnexBold.ttf"
  File "/oname=$PLUGINSDIR\logo.png" "${TAURIDIR}\installer\art\logo.png"
  File "/oname=$PLUGINSDIR\on.png" "${TAURIDIR}\installer\art\on.png"
  File "/oname=$PLUGINSDIR\off.png" "${TAURIDIR}\installer\art\off.png"
  File "/oname=$PLUGINSDIR\button.png" "${TAURIDIR}\installer\art\button.png"
  File "/oname=$PLUGINSDIR\button-over.png" "${TAURIDIR}\installer\art\button-over.png"
  !if "${UN}" == ""
    File "/oname=$PLUGINSDIR\start.png" "${TAURIDIR}\installer\art\start.png"
    File "/oname=$PLUGINSDIR\installing.png" "${TAURIDIR}\installer\art\installing.png"
    File "/oname=$PLUGINSDIR\ready.png" "${TAURIDIR}\installer\art\ready.png"
  !else
    File "/oname=$PLUGINSDIR\gone.png" "${TAURIDIR}\installer\art\gone.png"
  !endif

  ; Only this program sees the font.
  System::Call 'gdi32::AddFontResourceExW(w "$PLUGINSDIR\text.ttf", i 0x10, p 0)'
  System::Call 'gdi32::AddFontResourceExW(w "$PLUGINSDIR\bold.ttf", i 0x10, p 0)'
  ; It stays loaded between the calls below.
  System::Call 'kernel32::LoadLibraryW(w "gdiplus.dll")'
  System::Call '*(i 1, p 0, i 0, i 0) p .r1'
  System::Call 'gdiplus::GdiplusStartup(*p .r0, p r1, p 0)'
  System::Free $1

  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .s'
  Pop $Dpi
  ${If} $Dpi < 96
    StrCpy $Dpi 96
  ${EndIf}
  !insertmacro Font $TextFont "Harnex Text" 15
  !insertmacro Font $SmallFont "Harnex Text" 13
  !insertmacro Font $HeadFont "Harnex Bold" 42
  !insertmacro Font $KeyFont "Harnex Bold" 17
  !insertmacro Load "${UN}" on 20 20 $BoxOn
  !insertmacro Load "${UN}" off 20 20 $BoxOff

  ; A dark bar on Windows 10, and one as black as the window on Windows 11
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i 0, i 4)'
  SetCtlColors $HWNDPARENT ${INK} ${BLACK}

  ; What NSIS brings is put out of sight. Enter still presses its Next.
  StrCpy $0 1
  ${DoWhile} $0 < 1300
    ${If} $0 <> 1018
      GetDlgItem $1 $HWNDPARENT $0
      ${If} $1 <> 0
        System::Call 'user32::SetWindowPos(p r1, p 0, i -9000, i -9000, i 1, i 1, i 0x14)'
        ${If} $0 <= 3
          System::Call 'user32::GetWindowLongW(p r1, i -16) i .r2'
          IntOp $2 $2 & 0xFFFEFFFF
          System::Call 'user32::SetWindowLongW(p r1, i -16, i r2)'
        ${EndIf}
      ${EndIf}
    ${EndIf}
    IntOp $0 $0 + 1
    ${If} $0 = 4
      StrCpy $0 1000
    ${EndIf}
  ${Loop}

  ; Windows can be told to bring the pointer to the key that Enter presses. So that one waits behind the
  ; middle of the orange key, which is in the same place on every page, and does not draw over it.
  GetDlgItem $1 $HWNDPARENT 1
  System::Call 'user32::GetWindowLongW(p r1, i -16) i .r2'
  IntOp $2 $2 | 0x04000000
  System::Call 'user32::SetWindowLongW(p r1, i -16, i r2)'
  !insertmacro At 220 452 1 1
  System::Call 'user32::SetWindowPos(p r1, p 1, i $X, i $Y, i 1, i 1, i 0x10)'

  !insertmacro At 0 0 ${WINDOW_W} ${WINDOW_H}
  GetDlgItem $1 $HWNDPARENT 1018
  System::Call 'user32::SetWindowPos(p r1, p 0, i 0, i 0, i $W, i $H, i 0x14)'
  ; The window around that, in the middle of the screen
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -16) i .r2'
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -20) i .r3'
  System::Call '*(i 0, i 0, i $W, i $H) p .r4'
  System::Call 'user32::AdjustWindowRectExForDpi(p r4, i r2, i 0, i r3, i $Dpi)'
  System::Call '*$4(i .r5, i .r6, i .r7, i .r8)'
  IntOp $W $7 - $5
  IntOp $H $8 - $6
  System::Call 'user32::SystemParametersInfoW(i 0x30, i 0, p r4, i 0)'
  System::Call '*$4(i .r5, i .r6, i .r7, i .r8)'
  System::Free $4
  IntOp $X $5 + $7
  IntOp $X $X - $W
  IntOp $X $X / 2
  IntOp $Y $6 + $8
  IntOp $Y $Y - $H
  IntOp $Y $Y / 2
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i $X, i $Y, i $W, i $H, i 0x34)'
FunctionEnd

; The page on which files are copied is made by NSIS, so its parts are moved to where they belong.
Function ${UN}Copying
  FindWindow $Dialog "#32770" "" $HWNDPARENT
  !insertmacro At 0 0 ${WINDOW_W} ${WINDOW_H}
  System::Call 'user32::SetWindowPos(p $Dialog, p 0, i 0, i 0, i $W, i $H, i 0x14)'
  SetCtlColors $Dialog ${INK} ${BLACK}
  GetDlgItem $0 $Dialog 1016
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $Dialog 1027
  ShowWindow $0 ${SW_HIDE}
  System::Call 'user32::SetWindowPos(p r0, p 0, i -9000, i -9000, i 1, i 1, i 0x14)'

  !if "${UN}" == ""
    !insertmacro Load "${UN}" installing 500 540 $Bitmap
  !else
    !insertmacro Load "${UN}" gone 500 540 $Bitmap
  !endif
  !insertmacro At 420 0 500 540
  !insertmacro Child ${SS_BITMAP} "" $Made
  SendMessage $Made ${STM_SETIMAGE} ${IMAGE_BITMAP} $Bitmap
  !insertmacro Load "${UN}" logo 40 40 $Bitmap
  !insertmacro At ${LEFT} 44 40 40
  !insertmacro Child ${SS_BITMAP} "" $Made
  SendMessage $Made ${STM_SETIMAGE} ${IMAGE_BITMAP} $Bitmap
  !insertmacro At 100 53 200 28
  !insertmacro Child 0 "${PRODUCTNAME}" $Made
  SendMessage $Made ${WM_SETFONT} $KeyFont 1
  SetCtlColors $Made ${INK} ${BLACK}
  !insertmacro At ${LEFT} 148 370 110
  !if "${UN}" == ""
    !insertmacro Child 0 "$(copying)" $Headline
  !else
    !insertmacro Child 0 "$(removing)" $Headline
  !endif
  SendMessage $Headline ${WM_SETFONT} $HeadFont 1
  SetCtlColors $Headline ${INK} ${BLACK}

  GetDlgItem $0 $Dialog 1004
  System::Call 'uxtheme::SetWindowTheme(p r0, w "", w "")'
  System::Call 'user32::SetWindowLongW(p r0, i -20, i 0)'
  SendMessage $0 0x409 0 0x1F46F0
  SendMessage $0 0x2001 0 0x272727
  !insertmacro At ${LEFT} 446 ${COLUMN} 6
  System::Call 'user32::SetWindowPos(p r0, p 0, i $X, i $Y, i $W, i $H, i 0x34)'
  GetDlgItem $0 $Dialog 1006
  SendMessage $0 ${WM_SETFONT} $TextFont 1
  SetCtlColors $0 ${SOFT} ${BLACK}
  !insertmacro At ${LEFT} 412 ${COLUMN} 22
  System::Call 'user32::SetWindowPos(p r0, p 0, i $X, i $Y, i $W, i $H, i 0x14)'
FunctionEnd
!macroend

Var Headline
!insertmacro LookFunctions ""
!insertmacro LookFunctions "un."
