// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { lazy, Suspense, useState } from "react"
import type { DialogProps } from "./dialog-box"

/** The dialog's code, with its focus trap and motion: none of it is needed before one opens. */
export const loadDialog = () => import("./dialog-box")
const DialogBox = lazy(() => loadDialog().then((loaded) => ({ default: loaded.DialogBox })))

/** A dialog over the dimmed window (dialog-box.tsx), its code loaded the first time one opens. */
export function Dialog(props: DialogProps) {
  const [opened, setOpened] = useState(props.open)
  if (props.open && !opened) setOpened(true)
  if (!opened) return null
  return (
    <Suspense>
      <DialogBox {...props} />
    </Suspense>
  )
}
