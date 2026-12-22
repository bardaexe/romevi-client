; Copyright (c) 2026 ROME VI and the ROME VI contributors.
; SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

; Added to the uninstaller Tauri makes. An update runs the uninstaller too, and keeps the mark.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; src-tauri/src/online/pc_check.rs keeps it.
    Delete "$APPDATA\romevi\anti-cheat-mark.txt"
  ${EndIf}
!macroend
