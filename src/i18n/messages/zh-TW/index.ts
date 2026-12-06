import type { Messages } from "../en"
import type { Translation } from "../../types"
import common from "./common"
import shell from "./shell"
import dialogs from "./dialogs"
import legal from "./legal"
import library from "./library"
import settings from "./settings"
import format from "./format"
import bench from "./bench"
import progress from "./progress"

export const zhTW = { common, shell, dialogs, legal, library, settings, format, bench, progress } satisfies Translation<Messages>
