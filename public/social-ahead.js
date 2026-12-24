// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The first script of the overlay in the game (social.html), served as it is: it asks the launcher
// for what the first picture shows while the app's own file is still read. The app's first call of the
// same name and arguments takes the answer (src/api/social-link.ts; src/social/ahead.test.ts).
if (location.hostname === "social.romevi") {
  window.romeviAhead = new Map(
    [
      ["remembered", null],
      ["account_status", null],
      ["snapshot", null],
      ["public_servers", { query: "", offset: 0 }],
      ["local_server", null],
      ["social", { call: { name: "friends" } }],
    ].map(([name, args]) => {
      const given = JSON.stringify(args)
      const answer = fetch(`/api/${name}`, { method: "POST", headers: { "x-social-arguments": encodeURIComponent(given) } })
      // Whoever takes it hears of a failure.
      answer.catch(() => undefined)
      return [`${name} ${given}`, { answer, at: performance.now() }]
    }),
  )
}
