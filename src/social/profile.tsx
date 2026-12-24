// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ProfileView } from "@romevi/social/profile"
import { ArrowLeft } from "lucide-react"
import { Country } from "@/components/ui/picture"
import { useOpenProfile } from "@/features/social/open-profile"
import { useT } from "@/i18n"
import { PAGE_COLUMN } from "@/lib/layout"
import { cn } from "@/lib/utils"

/** Someone's profile, as the portal shows it. */
export function Profile({ user }: { user: string }) {
  const t = useT()
  const close = useOpenProfile((s) => s.show)
  return (
    <div className="h-full overflow-y-auto bg-page">
      <div className={cn(PAGE_COLUMN, "pt-6 pb-12")}>
        <button onClick={() => close(null)} className="inline-flex cursor-pointer items-center gap-1.5 text-body text-fg-3 hover:text-fg">
          <ArrowLeft className="size-4 rtl:rotate-180" /> {t("common.back")}
        </button>
        <ProfileView key={user} user={user} flag={(region) => <Country code={region} />} />
      </div>
    </div>
  )
}
