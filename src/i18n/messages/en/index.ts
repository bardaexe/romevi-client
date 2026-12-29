// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// English: the source of every message. Each namespace is its own file, so
// work on one part of the window doesn't touch the others.
import common from "./common"
import shell from "./shell"
import dialogs from "./dialogs"
import legal from "./legal"
import library from "./library"
import settings from "./settings"
import format from "./format"
import bench from "./bench"
import progress from "./progress"
import versions from "./versions"
import hardware from "./hardware"
import overlay from "./overlay"
import saveImport from "./saveImport"
import runtime from "./runtime"
import runtimeOptions from "./runtimeOptions"
import servers from "./servers"
import social from "./social"
import signedOut from "./signedOut"
import club from "./club"

export const en = { common, shell, dialogs, legal, library, settings, format, bench, progress, versions, hardware, overlay, saveImport, runtime, runtimeOptions, servers, social, signedOut, club } as const

export type Messages = typeof en
