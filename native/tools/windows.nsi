Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!define PRODUCT "NovelFa Native"
!define EXE "NovelFa-Native.exe"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovelFaNative"
!ifndef OUTPUT
    !define OUTPUT "NovelFa-Native-0.4-Setup.exe"
!endif
!ifndef DLLDIR
    !define DLLDIR "runtime"
!endif
Name "${PRODUCT}"
Caption "ناول‌فا ۰٫۴   |   نصب برای کاربر فعلی"
InstallDir "$LOCALAPPDATA\Programs\NovelFa Native"
OutFile "${OUTPUT}"
SetCompressor /SOLID lzma
SetCompressorDictSize 16
VIProductVersion "0.4.0.1"
VIAddVersionKey "FileDescription" "NovelFa Native Setup"
VIAddVersionKey "FileVersion" "0.4.0-preview.1"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "LegalCopyright" "NovelFa"
!define MUI_ICON "assets/icon.ico"
!define MUI_UNICON "assets/icon.ico"
!define MUI_WELCOMEPAGE_TITLE "نصب ناول‌فا ۰٫۴"
!define MUI_WELCOMEPAGE_TEXT "پیش از شروع، ناول‌فا و بتای دوم را ببندید و از کتابخانه پشتیبان بگیرید. این نسخه از همان کتابخانه استفاده می‌کند.$\r$\n$\r$\nنصب فقط برای کاربر فعلی انجام می‌شود. برای باز کردن EPUB به Microsoft Edge WebView2 Runtime نیاز دارید."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Farsi"
Function .onInit
    ${IfNot} ${RunningX64}
        MessageBox MB_OK|MB_ICONSTOP "این نسخه به ویندوز ۶۴ بیتی نیاز دارد."
        Abort
    ${EndIf}
    SetShellVarContext current
    SetRegView 64
FunctionEnd
Section "برنامه و راهنمای فارسی" Core
    SectionIn RO
    SetOutPath "$INSTDIR"
    SetOverwrite on
    File /oname=NovelFa-Native.exe "target/x86_64-pc-windows-gnu/release/novelfa-native.exe"
    File "${DLLDIR}/WebView2Loader.dll"
    File "${DLLDIR}/pdfium.dll"
    File "README-FA.txt"
    SetOutPath "$INSTDIR\licenses"
    File "licenses/*.txt"
    File "licenses/*.md"
    SetOutPath "$INSTDIR"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\NovelFa Native.lnk" "$INSTDIR\${EXE}"
    WriteRegStr HKCU "${KEY}" "DisplayName" "${PRODUCT}"
    WriteRegStr HKCU "${KEY}" "DisplayVersion" "0.4.0 Preview 1"
    WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\${EXE}"
    WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd
Section "میان‌بر روی دسکتاپ" Shortcut
    CreateShortcut "$DESKTOP\NovelFa Native.lnk" "$INSTDIR\${EXE}"
SectionEnd
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
    !insertmacro MUI_DESCRIPTION_TEXT ${Core} "نصب ناول‌فا و موتور نمایش PDF در پوشهٔ برنامه‌های حساب کاربری شما"
    !insertmacro MUI_DESCRIPTION_TEXT ${Shortcut} "یک میان‌بر برای اجرای برنامه روی دسکتاپ می‌سازد."
!insertmacro MUI_FUNCTION_DESCRIPTION_END
Section "Uninstall"
    SetShellVarContext current
    SetRegView 64
    Delete "$SMPROGRAMS\NovelFa Native.lnk"
    Delete "$DESKTOP\NovelFa Native.lnk"
    Delete "$INSTDIR\${EXE}"
    Delete "$INSTDIR\WebView2Loader.dll"
    Delete "$INSTDIR\pdfium.dll"
    Delete "$INSTDIR\README-FA.txt"
    Delete "$INSTDIR\licenses\Vazirmatn-WebView2.txt"
    Delete "$INSTDIR\licenses\PDFium.txt"
    Delete "$INSTDIR\licenses\Lucide.txt"
    Delete "$INSTDIR\licenses\Slint.md"
    Delete "$INSTDIR\licenses\DOMPurify.txt"
    Delete "$INSTDIR\licenses\Rust.txt"
    RMDir "$INSTDIR\licenses"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "${KEY}"
SectionEnd
