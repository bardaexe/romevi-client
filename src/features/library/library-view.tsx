import { BadgeCheck, ChevronDown, Copy, ExternalLink, Eye, EyeOff, FolderOpen, RefreshCw, RotateCcw, ShieldCheck, Star, SquareTerminal, Trash2, Undo2, Wrench, X } from "lucide-react"
import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { toast } from "sonner"
import { Aurora } from "@/components/art/aurora"
import { LiquidLogo } from "@/components/brand/liquid-logo"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Bone } from "@/components/shell/skeleton"
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/components/ui/menu"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { Trans, useT } from "@/i18n"
import { copyText, openLink, pickFolder } from "@/lib/api"
import { useBackdrop } from "@/lib/backdrops"
import { fps, hideHome, shortCommit, shortStage } from "@/lib/format"
import { allProjects, run, useAlias, useSelected, useStore } from "@/lib/store"
import type { Project, Snapshot } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useFpsConfidence, usePcFit } from "./build-badges"
import { leadSentence } from "./hero"
import { actionState, startPlay } from "./primary-action"
import { ProjectTabs } from "./project-tabs"
import { buildSystem, otherSystem, ScoreDelta, shortGpu, systemName } from "./activity-feed"
import { requestInstall } from "@/features/dialogs/trust-dialog"
import { askUpdate } from "./update-button"

/**
 * The library: the selected project over the art, with the one action that matters, and the
 * build's details (overview, graphics, launch options, notes, activity) right under it.
 */
export function LibraryView() {
  const snap = useStore((s) => s.snap)!
  const project = useSelected()
  // Nothing picked: an installed project, else the best listed one.
  useEffect(() => {
    if (project || snap.list.status === "loading") return
    const all = allProjects(snap)
    const pick = all.find((p) => p.installed) ?? snap.list.items[0] ?? all[0]
    if (pick) void run({ type: "select", repo: pick.repo })
  }, [project, snap])

  return (
    <Stage seed={project?.repo ?? "library"} below={project && <ProjectTabs project={project} />}>
      <GtaTitle />
      {project ? (
        <ProjectControls key={project.repo} project={project} />
      ) : snap.list.status === "error" ? (
        <ListError snap={snap} />
      ) : (
        <ControlsSkeleton />
      )}
    </Stage>
  )
}

const NONE: string[] = []


/**
 * The page frame: the art fills the page and stays put, with the project's column over its left
 * side. Scrolling moves the column up with the details sheet below it, so both stay readable,
 * while the art dims behind them. A "Details" hint at the bottom says there is more, shown only once the
 * pointer comes near the bottom (or the hint has keyboard focus), so it doesn't sit over the art.
 */
function Stage({ seed, below, children }: { seed: string; below?: React.ReactNode; children: React.ReactNode }) {
  const t = useT()
  const pictures = useStore((s) => (s.screenshot ? NONE : (s.snap?.backgrounds ?? NONE)))
  const playing = useStore((s) => !!s.snap?.job.running && s.snap.job.stage_kind === "playing")
  // Once the page scrolls, the nav and window controls get a ground of their own.
  const [scrolled, setScrolled] = useState(false)
  // The pointer is near the bottom of the hero, heading for the details: only then the hint shows.
  const [nearEnd, setNearEnd] = useState(false)
  const onHeroPointer = (e: React.PointerEvent<HTMLElement>) =>
    setNearEnd(e.clientY > e.currentTarget.getBoundingClientRect().bottom - 160)
  const column = useRef<HTMLDivElement>(null)
  // The sheet settles like a drawer: let go partway and it glides open (or shut, going back up).
  const settle = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const last = useRef({ top: 0, down: true })
  useEffect(() => () => clearTimeout(settle.current), [])
  // The hero column scales with the window (--ui, 0.72-1), so the art keeps most of a small window:
  // full size only from about 1320 x 860, a little over three quarters at the default size.
  const page = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const box = page.current
    if (!box) return
    const fit = () => {
      const ui = Math.min(1, Math.max(0.72, Math.min(box.clientWidth / 1320, box.clientHeight / 860)))
      box.style.setProperty("--ui", ui.toFixed(3))
    }
    fit()
    const watch = new ResizeObserver(fit)
    watch.observe(box)
    return () => watch.disconnect()
  }, [])
  // Set on the page straight from the scroll, not through React: 0 at rest, 1 a page down.
  const onScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const box = e.currentTarget
    box.style.setProperty("--cover", String(Math.min(1, box.scrollTop / Math.max(1, box.clientHeight))))
    // The hero shrinks and fades as the page scrolls: the logo, summary and downloads line first, then the
    // whole column. Once it is mostly gone it takes no clicks or focus, so nothing unseen can be pressed.
    const squish = Math.min(1, box.scrollTop / Math.max(1, box.clientHeight * 0.8))
    box.style.setProperty("--squish", String(squish))
    if (column.current) column.current.inert = squish > 0.45
    const top = box.scrollTop
    if (top !== last.current.top) last.current = { top, down: top > last.current.top }
    clearTimeout(settle.current)
    settle.current = setTimeout(() => {
      const sheet = document.getElementById("library-details")
      if (!sheet) return
      const open = sheet.offsetTop - 80
      const now = box.scrollTop
      if (now <= 0 || now >= open - 1) return
      // A small pull opens it; going back up, a small push closes it.
      const opening = last.current.down ? now > open * 0.12 : now > open * 0.88
      const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches
      box.scrollTo({ top: opening ? open : 0, behavior: still ? "auto" : "smooth" })
    }, 140)
    setScrolled(box.scrollTop > 24)
  }
  return (
    <div
      ref={page}
      className="h-full overflow-x-hidden overflow-y-auto bg-page [--cover:0] [--squish:0] [--ui:0.8] [container-type:size] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      onScroll={onScroll}
    >
      <div
        aria-hidden
        className={cn(
          "pointer-events-none sticky top-0 z-20 -mb-[80px] h-[80px] border-b border-line bg-ground/80 backdrop-blur-xl transition-opacity duration-200",
          scrolled ? "opacity-100" : "opacity-0",
        )}
      />
      {/* The art, pinned to the page: framed for the whole window (src/lib/backdrops.ts). */}
      <div aria-hidden className="sticky top-0 -mb-[100cqh] h-[100cqh] overflow-hidden">
        <div className="absolute inset-0 origin-center bg-[#1a1230] [container-type:size] [transform:translateY(calc(var(--cover)*-48px))_scale(calc(1+var(--cover)*0.08))]">
          {pictures.length ? <Aurora seed={seed} still={playing} pictures={pictures} art={null} /> : <GtaArt />}
        </div>
        <div className="absolute inset-0 bg-ground opacity-[calc(var(--cover)*0.6)]" />
      </div>
      <section
        className="relative flex min-h-[max(620px,100cqh)] flex-col justify-end"
        onPointerMove={below ? onHeroPointer : undefined}
        onPointerLeave={() => setNearEnd(false)}
      >
        <div
          ref={column}
          className="box-content mr-auto w-[min(calc(600px*var(--ui)),calc(100%-96px))] origin-bottom-left px-[56px] pt-[96px] opacity-[calc(1-var(--squish)*1.6)] [transform:scale(calc(1-var(--squish)*0.25))]"
          style={{ paddingBottom: below ? "calc(72px - var(--squish) * 40px)" : 48 }}
        >
          {/* zoom, not a transform: the smaller column also takes less room, so the art shows more. */}
          <div style={{ zoom: "var(--ui)" }}>{children}</div>
        </div>
        <CommunityLink />
        {below && (
          <div className="absolute bottom-[22px] left-1/2 -translate-x-1/2 opacity-[calc(1-var(--cover)*5)]">
            <button
              type="button"
              onClick={showDetails}
              className={cn(
                "flex cursor-pointer flex-col items-center gap-[2px] rounded-md px-3 py-1 text-[11px] leading-4 font-semibold tracking-[0.16em] text-white/55 uppercase transition-[opacity,color] duration-200 ease-out [text-shadow:0_1px_8px_rgb(20_10_35/0.6)] hover:text-white focus-visible:opacity-100",
                nearEnd ? "opacity-100" : "opacity-0",
              )}
            >
              {t("library.hero.details")}
              <ChevronDown aria-hidden className="size-4 animate-[hint-nudge_2.4s_ease-in-out_infinite] motion-reduce:animate-none" />
            </button>
          </div>
        )}
      </section>
      {below && (
        <div
          id="library-details"
          className="relative z-10 mx-[calc(max(0,1-var(--cover)*1.1)*14px)] min-h-[calc(100cqh-80px)] scroll-mt-[80px] rounded-t-[calc(max(0,1-var(--cover)*1.1)*24px)] border-t border-line bg-page px-4 pt-[18px] shadow-[0_-24px_60px_rgb(0_0_0/0.5)] backdrop-blur-2xl"
        >
          {below}
        </div>
      )}
    </div>
  )
}

const FLUXER_INVITE = "https://fluxer.gg/U4KIVqnB"

/**
 * The community server, in the hero's bottom-right corner: the glossy liquid logo. It pours in once
 * when the hero appears (a squashed droplet that springs out into the disc); pointing at it (or
 * tabbing to it) stirs the liquid, and the usual tooltip says where it goes.
 */
function CommunityLink() {
  const t = useT()
  // Always on show: it pours in once when the hero appears; hovering stirs the liquid.
  const [shown, setShown] = useState(false)
  const [stirred, setStirred] = useState(false)
  useEffect(() => {
    const id = requestAnimationFrame(() => setShown(true))
    return () => cancelAnimationFrame(id)
  }, [])
  return (
    <Tooltip label={t("library.hero.communityHint")} side="left">
      <a
        href={FLUXER_INVITE}
        aria-label={t("library.hero.community")}
        data-shown={shown}
        onClick={(e) => {
          e.preventDefault()
          openLink(FLUXER_INVITE)
        }}
        onPointerEnter={() => setStirred(true)}
        onPointerLeave={() => setStirred(false)}
        onFocus={() => setStirred(true)}
        onBlur={() => setStirred(false)}
        className="group absolute right-[36px] bottom-[36px] size-16 cursor-pointer rounded-full opacity-[calc(1-var(--squish,0)*2.2)] outline-none"
      >
        <span
          className={cn(
            // A dark drop shadow lifts it off the art; a faint pink bloom matches the lens's rim light.
            "absolute inset-0 rounded-full opacity-0 [scale:0.5] [filter:drop-shadow(0_8px_20px_rgb(16_19_63/0.7))_drop-shadow(0_0_10px_rgb(255_100_159/0.32))]",
            // Out: a quick drain. In: a springy pour that overshoots and settles.
            "[transition:scale_260ms_cubic-bezier(.5,0,.75,0),opacity_220ms_ease-in_40ms]",
            "group-data-[shown=true]:opacity-100 group-data-[shown=true]:[scale:1] group-data-[shown=true]:[transition:scale_560ms_cubic-bezier(.3,1.75,.45,1),opacity_160ms_ease-out]",
            "group-focus-visible:shadow-[0_0_0_2px_var(--color-focus)]",
            // Hovered: a little swell as the liquid stirs.
            "group-hover:group-data-[shown=true]:[scale:1.08]",
            // Reduced motion: no shape change, only a fade.
            "motion-reduce:[scale:1]! motion-reduce:[transition:opacity_200ms_ease-out]!",
          )}
        >
          {/* The droplet: flattened and lumpy at rest, springing round on its own beat so it wobbles. */}
          <span
            className={cn(
              "block size-full overflow-hidden [border-radius:44%_56%_62%_38%/58%_42%_58%_42%] [transform:scale(1.18,0.66)]",
              "[transition:transform_260ms_cubic-bezier(.5,0,.75,0),border-radius_260ms_ease-in]",
              "group-data-[shown=true]:[border-radius:50%] group-data-[shown=true]:[transform:none] group-data-[shown=true]:[transition:transform_680ms_cubic-bezier(.25,1.9,.4,1),border-radius_520ms_cubic-bezier(.3,1.4,.5,1)]",
              "motion-reduce:[border-radius:50%]! motion-reduce:[transform:none]!",
            )}
          >
            <LiquidLogo size={64} speed={2.4} stirred={stirred} finish="gloss" className="block" />
          </span>
        </span>
      </a>
    </Tooltip>
  )
}

function showDetails() {
  document.getElementById("library-details")?.scrollIntoView({ behavior: "smooth", block: "start" })
}

function GtaArt() {
  const b = useBackdrop()
  const vars = { "--art-aspect": b.aspect, "--art-anchor": b.anchor, "--art-target": b.target, "--art-ty": b.ty } as React.CSSProperties
  return (
    <>
      <img key={b.id} src={b.src} alt="" className="gta-art animate-[fade-in_400ms_ease-out]" style={vars} draggable={false} />
      {/* Darker on the left for the type, and toward the ground. */}
      <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(90deg,rgb(17_10_32/0.66)_0%,rgb(17_10_32/0.42)_38%,transparent_66%)]" />
      <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(0deg,rgb(13_9_24/0.55)_0%,rgb(13_9_24/0.22)_20%,transparent_38%)]" />
      <div className="pointer-events-none absolute inset-x-0 top-0 h-[120px] bg-[linear-gradient(180deg,rgb(13_9_24/0.45),transparent)]" />
    </>
  )
}

/** The GTA VI logo, for the game every build on the list plays. */
function GtaTitle() {
  return (
    <div className="opacity-[calc(1-var(--squish,0)*2.2)]">
      {/* i18n-ignore: the game's name */}
      <img src="/gta6/logo.svg" alt="Grand Theft Auto VI" className="h-[76px] w-[100px] drop-shadow-[0_6px_18px_rgb(30_10_50/0.45)]" draggable={false} />
    </div>
  )
}

/** The build's name, who made it, and its first sentence: what the player reads first. */
function Identity({ project: p }: { project: Project }) {
  const t = useT()
  const alias = useAlias()(p)
  const screenshot = useStore((s) => s.screenshot)
  const lead = screenshot ? null : leadSentence(p.summary)
  const platform = useStore((s) => s.snap?.brand.platform)
  const mine = buildSystem(platform)
  const a = p.listing.activity
  // Who made it, as actiVIty names them (no names in screenshots), and the system it is made for
  // when it isn't the player's: said plainly, nothing is blocked.
  const author = screenshot ? null : a?.author?.trim() || null
  const other = otherSystem(a, platform)
  return (
    <div className="mt-[24px]">
      <div className="flex items-center gap-[14px]">
        <ProjectAvatar project={p} owner={alias.owner} size={48} className="shadow-[0_8px_20px_rgb(0_0_0/0.45)]" />
        <h1 className="min-w-0 truncate font-display text-[40px] leading-[46px] font-bold tracking-[-0.03em] text-white [text-shadow:0_2px_20px_rgb(20_10_35/0.55)]">{alias.name}</h1>
        {p.verified && (
          <Tooltip label={t("library.hero.verifiedBy")}>
            <BadgeCheck aria-label={t("library.hero.verified")} tabIndex={0} className="size-6 shrink-0 text-accent-art outline-none" />
          </Tooltip>
        )}
      </div>
      {(author || other) && (
        <p className="mt-[8px] flex flex-wrap items-center gap-x-[10px] text-[14px] leading-5 text-white/60 [text-shadow:0_1px_8px_rgb(20_10_35/0.6)]">
          {author && <span dir="auto">{t("library.activitySite.by", { author })}</span>}
          {author && other && <span aria-hidden className="text-white/30">·</span>}
          {other && mine && (
            <Tooltip label={t("library.activitySite.madeForTip", { system: systemName(other), yours: systemName(mine) })}>
              <span tabIndex={0} className="cursor-default rounded-xs font-semibold text-white/90 outline-none">{t("library.activitySite.madeFor", { system: systemName(other) })}</span>
            </Tooltip>
          )}
        </p>
      )}
      {lead && (
        <p
          className="mt-[14px] max-w-[460px] text-[15px] leading-[22px] text-pretty text-white/80 opacity-[calc(1-var(--squish,0)*2.2)] [text-shadow:0_1px_10px_rgb(20_10_35/0.7)]"
          data-selectable
          dir="auto"
        >
          {lead}
        </p>
      )}
    </div>
  )
}

/**
 * At most three figures in one type: the frame rate (the player's own when measured here), the
 * actiVIty score, and how the build fits this PC. Accuracy, where it was measured and how far it
 * can be trusted are in the fps figure's tooltip; only what is known shows.
 */
function Stats({ project: p }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const pcFit = usePcFit(p)
  const confidence = useFpsConfidence(p)
  const f = fps(p)
  const a = p.listing.activity
  // actiVIty's numbers link back to the build's page there (its terms); not in screenshots.
  const url = !screenshot && a ? p.listing.url : null
  const open = url ? () => openLink(url) : undefined
  const stats: { id: string; value: React.ReactNode; label: string; tip?: React.ReactNode; onClick?: () => void }[] = []
  const accuracy = p.render != null && (p.render > 0 || f != null) ? `${t("library.hero.accuracy")}: ${Math.round(p.render * 100)}%` : null
  if (p.personal_fps != null)
    stats.push({
      id: "personal",
      value: `${p.personal_fps.toFixed(1)} fps`,
      label: t("library.hero.personalFps"),
      tip: statTip([f != null && `${t("library.hero.average")}: ${f} fps`, accuracy, confidence]),
    })
  else if (f != null) {
    // Where the figure was measured, when actiVIty says: the card, and whether it was its reference PC.
    const gpu = a?.bench_gpu?.trim() || null
    const card = gpu && shortGpu(gpu)
    const where = a?.reference_rig
      ? gpu
        ? t("library.activitySite.measuredRef", { gpu })
        : t("library.activitySite.referencePcOnly")
      : gpu && t("library.activitySite.measuredWith", { gpu })
    stats.push({
      id: "fps",
      value: `${f} fps`,
      label: card
        ? t(a?.reference_rig ? "library.activitySite.fpsOnRef" : "library.activitySite.fpsOn", { gpu: card })
        : a?.reference_rig
          ? t("library.activitySite.fpsRef")
          : t("library.hero.average"),
      tip: statTip([where, accuracy, confidence, where && open && t("library.activitySite.open")]),
      onClick: where ? open : undefined,
    })
  }
  if (a?.score != null)
    stats.push({
      id: "score",
      value: (
        <span className="inline-flex items-baseline gap-[8px]">
          <span>
            {Math.round(a.score)}
            <span className="text-[14px] font-medium text-white/55">/100</span>
          </span>
          <ScoreDelta delta={a.score_delta} className="text-[12.5px] font-medium tracking-normal text-white/60" />
        </span>
      ),
      label: t("library.activitySite.scoreStat"),
      tip: statTip([a.status, open && t("library.activitySite.open")]),
      onClick: open,
    })
  if (pcFit)
    stats.push({
      id: "fit",
      value: (
        <span>
          {pcFit.value}
          <span className="text-[14px] font-medium text-white/55">/100</span>
        </span>
      ),
      label: pcFit.label,
      tip: statTip(pcFit.tip),
    })
  if (!stats.length) return null
  // Every figure has its divider before it, pulled out past the clipped edge: when the row wraps,
  // each line starts without one.
  return (
    <div className="mt-[28px] overflow-x-clip">
      <dl className="-ms-[23px] flex flex-wrap items-stretch gap-y-3 [text-shadow:0_1px_10px_rgb(20_10_35/0.6)]">
        {stats.map((s, i) => {
          const hasTip = !!s.tip
          const value = <span dir="ltr">{s.value}</span>
          const body = (
            <div
              className={cn(
                "group relative flex flex-col-reverse border-s border-white/20 ps-[22px]",
                i < stats.length - 1 && "pe-[22px]",
                hasTip && !s.onClick && "cursor-help rounded-xs",
              )}
              tabIndex={hasTip && !s.onClick ? 0 : undefined}
            >
              <dt className={cn("mt-[2px] max-w-[280px] truncate text-[12.5px] leading-4 text-white/60", s.onClick && "transition-colors duration-150 group-hover:text-white/85")}>{s.label}</dt>
              <dd className="font-display text-[20px] leading-[24px] font-semibold tracking-[-0.01em] text-white tabular-nums">
                {s.onClick ? (
                  <Tooltip label={s.tip}>
                    {/* The whole figure is the link: the button's ::after covers its label too. */}
                    <button type="button" onClick={s.onClick} className="cursor-pointer rounded-xs outline-none after:absolute after:inset-0 after:content-[''] focus-visible:shadow-[0_0_0_2px_var(--color-focus)]">
                      {value}
                    </button>
                  </Tooltip>
                ) : (
                  value
                )}
              </dd>
            </div>
          )
          return hasTip && !s.onClick ? <Tooltip key={s.id} label={s.tip}>{body}</Tooltip> : <div key={s.id} className="contents">{body}</div>
        })}
      </dl>
    </div>
  )
}

/** A stat's tooltip, a line or two of plain text; undefined when there is nothing to say. */
function statTip(lines: (string | null | undefined | false)[]): React.ReactNode | undefined {
  const shown = lines.filter((l): l is string => !!l)
  return shown.length ? shown.map((l, i) => <span key={i} className="block">{l}</span>) : undefined
}

type Tone = "amber" | "green" | "pink" | "red" | "grey"
// Plain dots: no glow and no pulse. The button already shows when something is running.
const DOT: Record<Tone, string> = {
  amber: "bg-warn",
  green: "bg-ok",
  pink: "bg-accent",
  red: "bg-bad",
  grey: "bg-white/45",
}

const BIG = "h-[54px] w-[220px] rounded-lg text-[17px] font-bold tracking-[0.08em] uppercase"
/** The main action in VIPortLive pink. */
const BIG_PRIMARY =
  "cursor-pointer bg-accent text-white shadow-[inset_0_1px_0_rgb(255_255_255/0.22),0_10px_30px_-8px_color-mix(in_srgb,var(--color-accent)_70%,transparent)] transition-[background-color,transform,opacity] duration-150 hover:bg-accent-hover active:translate-y-px disabled:cursor-default disabled:opacity-55 disabled:hover:bg-accent disabled:active:translate-y-0"

/** Who made it, the button and kebab, where it comes from, its status and the downloads folder. */
function ProjectControls({ project: p }: { project: Project }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const open = useStore((s) => s.open)
  const setTab = useStore((s) => s.setTab)
  const alias = useAlias()
  const state = actionState(p, snap, (q) => alias(q).name)
  const showLog = () => {
    setTab("activity")
    document.getElementById("library-details")?.scrollIntoView({ behavior: "smooth", block: "start" })
  }
  const link = (label: React.ReactNode, onClick: () => void) => (
    <button type="button" onClick={onClick} className="cursor-pointer text-accent-art underline-offset-2 hover:underline">
      {label}
    </button>
  )
  const job = p.build_job ?? (snap.job.repo === p.repo ? snap.job : null)
  const failed = !!job?.failed

  let label: React.ReactNode
  let onClick: (() => void) | undefined
  let tone: Tone
  let status: React.ReactNode
  switch (state.kind) {
    case "install":
      label = t("library.action.download")
      onClick = () => requestInstall(p)
      // Not installed yet is nothing wrong: grey, not a warning colour.
      tone = "grey"
      status = t("library.status.notInstalled")
      break
    case "busy":
      label = (
        // One line in the fixed-size button (a short stage, cut if a language runs long): the full stage is in the status line below.
        <span className="flex min-w-0 items-center justify-center gap-3 px-4 whitespace-nowrap">
          <Spinner className="size-5 shrink-0" /> <span className="truncate">{state.label}</span>
        </span>
      )
      tone = "pink"
      status = <>{job?.stage ?? snap.job.stage} · {link(t("library.note.viewLog"), showLog)}</>
      break
    case "waiting":
      label = t("library.action.waiting")
      tone = "amber"
      status = state.other ? t("library.note.waitingFor", { name: state.other }) : t("library.note.waitingForJob")
      break
    case "queued":
      label = t("library.action.queued")
      tone = "grey"
      status = <Trans k="library.status.queued" tags={{ link: (s) => link(s, () => void run({ type: "unqueue", repo: p.repo })) }} />
      break
    case "setup":
      label = t("library.action.setUp")
      onClick = () => open({ kind: "setup", repo: p.repo })
      tone = "amber"
      status = state.reason
      break
    case "update":
      label = t("library.action.update")
      onClick = () => askUpdate(p.repo)
      tone = "amber"
      status = <Trans k="library.status.update" tags={{ link: (s) => link(s, () => void startPlay(p.repo)) }} />
      break
    case "play":
      label = t("library.action.play")
      onClick = () => void startPlay(p.repo)
      tone = failed ? "red" : "green"
      status = failed ? (
        <>{job?.stage ?? snap.job.stage} · {link(t("library.fix"), () => void run({ type: "fix", repo: p.repo }))} · {link(t("library.note.viewLog"), showLog)}</>
      ) : (
        [p.activity?.last_run ? t("library.status.lastPlayed", { time: p.activity.last_run }) : t("library.status.ready"), p.playtime && `${t("library.hero.playtime")} ${p.playtime}`]
          .filter(Boolean)
          .join(" · ")
      )
      break
    case "stop":
      label = t("library.action.stop")
      onClick = () => void run({ type: "stop" })
      tone = "green"
      status = <>{t("library.status.playing")} · {link(t("library.note.viewLog"), showLog)}</>
      break
    case "nothing":
      label = t("library.action.built")
      tone = "grey"
      status = t("library.status.nothing")
      break
  }

  // A queued project says so, even when its last build failed.
  if (failed && job && state.kind !== "queued") {
    if (state.kind !== "busy") label = <span className="block px-4">{shortStage(job.stage_kind, job.stage)}</span>
    tone = "red"
    status = <>{job.stage} · {state.kind === "play" && <>{link(t("library.fix"), () => void run({ type: "fix", repo: p.repo }))} · </>}{link(t("library.note.viewLog"), showLog)}</>
  }

  return (
    <>
      <Identity project={p} />
      <div className="mt-[24px] flex items-center gap-[12px]">
        <button
          type="button"
          disabled={!onClick}
          aria-busy={state.kind === "busy" || undefined}
          onClick={onClick}
          className={cn(BIG, BIG_PRIMARY, state.kind === "stop" && "bg-bad shadow-none hover:bg-bad/90")}
        >
          {label}
        </button>
        <Kebab project={p} />
      </div>

      <p className="mt-[16px] flex min-h-[18px] items-start gap-[9px] text-[14.5px] leading-[18px] font-bold text-white [text-shadow:0_1px_8px_rgb(20_10_35/0.6)]">
        <span className={cn("mt-[5.5px] size-[7px] shrink-0 rounded-full", DOT[tone])} aria-hidden />
        <span role="status" className="min-w-0">{status}</span>
      </p>

      <Stats project={p} />
      {/* Where builds download to matters only before this one is installed. */}
      {!p.installed && <DownloadsLine project={p} />}
    </>
  )
}

/**
 * The quiet last line: the build's commit once built, where builds
 * download to, Change, and the way in for a copy the player already has.
 */
function DownloadsLine({ project: p }: { project: Project }) {
  const t = useT()
  const tagged = p.release && p.release.kind !== "repo" ? p.release : null
  const commit = p.built && !tagged ? shortCommit(p.built) : null
  const snap = useStore((s) => s.snap)!
  const open = useStore((s) => s.open)
  const screenshot = useStore((s) => s.screenshot)
  // The player's account name never shows: the home folder reads "/user/...".
  const path = screenshot ? "C:\\Games\\romevi" : hideHome(snap.settings.workspace)
  const busy = snap.job.running
  return (
    <p className="mt-[22px] flex flex-wrap items-center gap-x-[16px] gap-y-1 text-[13px] leading-[18px] whitespace-nowrap text-white/60 opacity-[calc(1-var(--squish,0)*2.2)] [text-shadow:0_1px_6px_rgb(20_10_35/0.6)]">
      {tagged && (
        <>
          <span>{t("library.identity.release", { tag: tagged.tag })}</span>
          <span aria-hidden className="-mx-[6px] text-white/30">·</span>
        </>
      )}
      {commit && (
        <>
          <span>{t("library.identity.build", { commit })}</span>
          <span aria-hidden className="-mx-[6px] text-white/30">·</span>
        </>
      )}
      <span>{t("library.downloads.to")}</span>
      <Tooltip label={<span className="font-mono break-all">{path}</span>}>
        <span tabIndex={0} className="-ms-[10px] inline-block max-w-[150px] cursor-default truncate rounded-[2px] align-bottom" aria-label={t("library.downloads.folder", { path })} dir="ltr">
          {path}
        </span>
      </Tooltip>
      <button
        type="button"
        disabled={busy}
        title={busy ? t("library.downloads.wait") : undefined}
        onClick={async () => {
          const dir = await pickFolder(t("library.downloads.pickTitle"))
          if (dir) void run({ type: "choose_install_dir", path: dir })
        }}
        className="cursor-pointer rounded-[2px] text-accent-art underline-offset-2 hover:underline disabled:cursor-default disabled:opacity-50 disabled:hover:no-underline"
      >
        {t("library.downloads.change")}
      </button>
      <button type="button" onClick={() => open({ kind: "import", local: true })} className="cursor-pointer rounded-[2px] text-accent-art underline-offset-2 hover:underline">
        {t("library.downloads.have")}
      </button>
    </p>
  )
}

/** The square button beside the main one: everything else the project can do. */
function Kebab({ project: p }: { project: Project }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const open = useStore((s) => s.open)
  const screenshot = useStore((s) => s.screenshot)
  const busy = snap.job.running || snap.active_builds > 0
  return (
    <Menu>
      <MenuTrigger asChild>
        <button
          type="button"
          aria-label={t("library.hero.more")}
          className="grid size-[54px] cursor-pointer place-items-center rounded-lg border border-white/15 bg-black/55 text-white shadow-[0_2px_10px_rgb(0_0_0/0.3)] backdrop-blur-md transition-colors hover:bg-black/70 data-[state=open]:border-accent/60 data-[state=open]:bg-black/70"
        >
          <svg viewBox="0 0 6 26" className="h-[26px] w-[6px]" fill="currentColor" aria-hidden>
            <circle cx="3" cy="3" r="2.7" />
            <circle cx="3" cy="13" r="2.7" />
            <circle cx="3" cy="23" r="2.7" />
          </svg>
        </button>
      </MenuTrigger>
      <MenuContent className="font-sans">
        <MenuItem onSelect={() => void run({ type: "set_favorite", repo: p.repo, on: !p.favorite })}>
          <Star className={p.favorite ? "fill-current" : undefined} /> {t(p.favorite ? "library.menu.unfavorite" : "library.menu.favorite")}
        </MenuItem>
        <MenuItem onSelect={() => void run({ type: "set_watched", repo: p.repo, on: !p.watched })}>
          {p.watched ? <EyeOff /> : <Eye />} {t(p.watched ? "library.menu.unwatch" : "library.menu.watch")}
        </MenuItem>
        <MenuSeparator />
        {p.playtime && (
          <>
            <MenuItem disabled={busy} onSelect={() => void run({ type: "reset_personal_fps", repo: p.repo })}>
              {t("library.hero.resetPersonalFps")}
            </MenuItem>
            <MenuItem onSelect={() => void run({ type: "set_include_exact60_fps", include: !snap.settings.include_exact_60_fps })}>
              {t(snap.settings.include_exact_60_fps ? "library.hero.exclude60Fps" : "library.hero.include60Fps")}
            </MenuItem>
            <MenuSeparator />
          </>
        )}
        {p.installed && p.kind === "git" && (
          <MenuItem disabled={p.checking} onSelect={() => void run({ type: "check_repo", repo: p.repo })}>
            <RefreshCw /> {t("library.menu.checkUpdates")}
          </MenuItem>
        )}
        {p.installed && (
          <MenuItem disabled={busy} onSelect={() => void run({ type: "fix", repo: p.repo })}>
            <ShieldCheck /> {t("library.fix")}
          </MenuItem>
        )}
        {p.installed && snap.settings.developer.on && (
          <MenuItem disabled={busy} onSelect={() => void run({ type: "dev_run", repo: p.repo })}>
            <SquareTerminal /> {t("library.menu.devRun")}
          </MenuItem>
        )}
        {p.installed && !p.standalone && p.kind !== "local" && (
          <MenuItem disabled={busy || !snap.files.ok} onSelect={() => void run({ type: "warm", repo: p.repo })}>
            <Wrench /> {t("library.menu.warm")}
          </MenuItem>
        )}
        {p.previous_build !== null && (
          <MenuItem disabled={busy} onSelect={() => void run({ type: "rollback", repo: p.repo })}>
            <Undo2 /> {p.previous_build ? t("library.note.restoreCommit", { commit: shortCommit(p.previous_build)! }) : t("library.note.restore")}
          </MenuItem>
        )}
        {p.installed && p.kind === "git" && (
          <MenuItem disabled={snap.job.running || !!p.build_job?.running} onSelect={() => askUpdate(p.repo)}>
            <RotateCcw /> {t("library.menu.reinstall")}
          </MenuItem>
        )}
        {!screenshot && (
          <MenuItem disabled={!p.installed} onSelect={() => void run({ type: "open", what: "project_folder", repo: p.repo })}>
            <FolderOpen /> {t("library.menu.showInFolder")}
          </MenuItem>
        )}
        {p.web_url && !screenshot && (
          <>
            <MenuItem onSelect={() => openLink(p.web_url!)}>
              <ExternalLink /> {t("library.hero.openRepo")}
            </MenuItem>
            <MenuItem onSelect={() => copyText(p.web_url!).then(() => toast.success(t("library.menu.linkCopied"))).catch((e) => toast.error(String(e)))}>
              <Copy /> {t("library.menu.copyLink")}
            </MenuItem>
          </>
        )}
        {(p.installed && p.kind !== "local") || p.custom ? <MenuSeparator /> : null}
        {p.installed && p.kind !== "local" && (
          <MenuItem tone="danger" disabled={busy} onSelect={() => open({ kind: "uninstall", repo: p.repo })}>
            <Trash2 /> {t("library.menu.uninstall")}
          </MenuItem>
        )}
        {p.custom && p.kind === "git" && (
          <MenuItem tone="danger" onSelect={() => void run({ type: "remove_custom", repo: p.repo }, t("library.menu.removed"))}>
            <X /> {t("library.menu.remove")}
          </MenuItem>
        )}
      </MenuContent>
    </Menu>
  )
}

function ListError({ snap }: { snap: Snapshot }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  return (
    <>
      <h1 className="mt-[22px] font-display text-[28px] leading-[34px] font-bold tracking-[-0.02em] text-white">{t("library.listError.title")}</h1>
      <div className="mt-[20px]">
        <button type="button" onClick={() => void run({ type: "refresh_projects" })} className={cn(BIG, BIG_PRIMARY)}>
          {t("common.retry")}
        </button>
      </div>
      <p className="mt-[18px] text-[12px] leading-[15px] font-semibold tracking-[0.16em] text-white/65 uppercase">{t("library.listError.source")}</p>
      <p className="mt-[7px] flex items-start gap-[9px] text-[14px] leading-[18px] font-bold text-white">
        <span className={cn("mt-[5.5px] size-[7px] shrink-0 rounded-full", DOT.red)} aria-hidden />
        <span role="alert">{t("library.listError.body")}</span>
      </p>
      {!screenshot && snap.list.error && (
        <p className="mt-2 text-[12px] leading-4 text-white/65" data-selectable>
          {snap.list.error}
        </p>
      )}
    </>
  )
}

function ControlsSkeleton() {
  const t = useT()
  return (
    <div aria-busy="true" aria-label={t("library.loading")}>
      <div className="mt-[24px] flex items-center gap-[14px]">
        <Bone className="size-12 rounded-[12px]" />
        <Bone className="h-9 w-[240px] rounded-md" />
      </div>
      <Bone className="mt-[14px] h-[14px] w-[480px] max-w-full" />
      <Bone className="mt-[8px] h-[14px] w-[320px]" />
      <div className="mt-[24px] flex gap-[12px]">
        <Bone className="h-[54px] w-[220px] rounded-lg" />
        <Bone className="size-[54px] rounded-lg" />
      </div>
      <Bone className="mt-[16px] h-[14px] w-[280px]" />
      <div className="mt-[28px] flex gap-[22px]">
        {[64, 52, 56].map((w) => (
          <div key={w} className="space-y-2">
            <Bone className="h-5" style={{ width: w }} />
            <Bone className="h-3 w-14" />
          </div>
        ))}
      </div>
      <Bone className="mt-[22px] h-[14px] w-[360px]" />
    </div>
  )
}

/** The library before the first snapshot: the art and logo at once, the controls as bones. */
export function LibrarySkeleton() {
  return (
    <Stage seed="library">
      <GtaTitle />
      <ControlsSkeleton />
    </Stage>
  )
}
