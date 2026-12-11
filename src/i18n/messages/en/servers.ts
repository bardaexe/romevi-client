// The server list page (src/features/servers/servers-view.tsx): servers online now, from the portal.
export default {
  title: "Servers",
  description: "Every listed server that is online right now.",
  search: "Search servers",
  refresh: "Refresh",
  summary: "{servers} servers · {players} players",
  players: "{players}/{max}",
  playersLabel: "Players",
  copyAddress: "Copy address",
  copied: "Address copied",
  copyFailed: "The address could not be copied.",
  more: "Show more",
  empty: {
    title: "No servers online",
    body: "Servers appear here while they run with a license key from the portal.",
  },
  noMatch: {
    title: "No servers match",
    body: "Try another name or tag.",
  },
  failed: "The server list could not load.",
} as const
