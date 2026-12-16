// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { installProject } from "@/api/install"
import { Button, type ButtonProps } from "@/components/ui/button"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * The one Update entry point, for every control that replaces an installed build
 * (Update, Reinstall, the sidebar's menu): starts the install, after the warning
 * (`UpdateWarningDialog`, opened from the store) unless the player turned it off.
 */
export function askUpdate(repo: string) {
  const { snap, open } = useStore.getState()
  if (snap?.settings.skip_update_warning) void run(installProject(repo))
  else open({ kind: "update", repo })
}

/** An Update button that goes through the warning. */
export function UpdateButton({ repo, children, ...props }: ButtonProps & { repo: string }) {
  return (
    <Button {...props} onClick={() => askUpdate(repo)}>
      {children}
    </Button>
  )
}
