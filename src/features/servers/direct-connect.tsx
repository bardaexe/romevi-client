// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Link2 } from "lucide-react"
import { lazy, Suspense, useState } from "react"
import { Button } from "@/components/ui/button"
import { useT } from "@/i18n"

/** The dialog, a file of its own: the server list shows first. */
const DirectConnectDialog = lazy(() => import("./direct-connect-dialog").then((loaded) => ({ default: loaded.DirectConnectDialog })))

/** "Direct connect" beside the search: joins a server by its address or link. */
export function DirectConnectButton() {
  const t = useT()
  const [open, setOpen] = useState(false)
  return (
    <>
      <Button className="shrink-0" onClick={() => setOpen(true)}>
        <Link2 /> {t("servers.direct.title")}
      </Button>
      {open && (
        <Suspense>
          <DirectConnectDialog close={() => setOpen(false)} />
        </Suspense>
      )}
    </>
  )
}
