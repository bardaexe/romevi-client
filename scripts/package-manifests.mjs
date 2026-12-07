#!/usr/bin/env node
// Writes the package-manager files for one release from its latest.json:
//   bucket/vilauncher.json      Scoop (Windows), this repo is the bucket
//   Casks/vilauncher.rb         Homebrew (macOS), this repo is the tap
//   packaging/aur/PKGBUILD      AUR vilauncher-bin (Arch Linux), from the .deb
//   packaging/aur/.SRCINFO
// The release workflow runs it after publishing and commits the result (docs/PACKAGES.md).
//
//   node scripts/package-manifests.mjs <latest.json> [--out <repo root>]

import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';

const REPO = 'dazacode/vilauncher';
const HOME = `https://github.com/${REPO}`;
const DESC = 'A community launcher for VIctory-based projects';
const LICENSE = 'GPL-3.0-or-later';

export function manifests(latest) {
  const version = latest.version;
  if (!/^\d+\.\d+\.\d+$/.test(version ?? '')) throw new Error(`latest.json: bad version ${version}`);
  const find = (test, what) => {
    const asset = latest.assets.find((a) => test(a.name));
    if (!asset) throw new Error(`latest.json: no ${what}`);
    if (!/^[0-9a-f]{64}$/.test(asset.sha256)) throw new Error(`latest.json: bad sha256 for ${asset.name}`);
    return asset;
  };
  const exe = find((n) => n === 'VILauncher.exe', 'VILauncher.exe');
  const dmg = find((n) => n.endsWith('.dmg'), '.dmg');
  const deb = find((n) => n.endsWith('_amd64.deb'), 'amd64 .deb');
  const download = (name) => `${HOME}/releases/download/v${version}/${name}`;

  const scoop =
    JSON.stringify(
      {
        version,
        description: DESC,
        homepage: HOME,
        license: LICENSE,
        notes: 'VILauncher updates itself; `scoop update vilauncher` also works.',
        url: download(exe.name),
        hash: exe.sha256,
        bin: 'VILauncher.exe',
        shortcuts: [['VILauncher.exe', 'VILauncher']],
        checkver: 'github',
        autoupdate: { url: `${HOME}/releases/download/v$version/VILauncher.exe` },
      },
      null,
      4,
    ) + '\n';

  const dmgName = dmg.name.replace(version, '#{version}');
  const cask = `cask "vilauncher" do
  version "${version}"
  sha256 "${dmg.sha256}"

  url "${HOME}/releases/download/v#{version}/${dmgName}"
  name "VILauncher"
  desc "Community launcher for VIctory-based game projects"
  homepage "${HOME}"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on macos: ">= :ventura"

  app "VILauncher.app"

  zap trash: [
    "~/Library/Application Support/VILauncher",
    "~/Library/Caches/com.viportlive.vilauncher",
    "~/Library/Saved Application State/com.viportlive.vilauncher.savedState",
    "~/Library/WebKit/com.viportlive.vilauncher",
  ]
end
`;

  const debName = deb.name.replace(version, '${pkgver}');
  const pkgbuild = `# Maintainer: VIPortLive team <${HOME}>
# Written by scripts/package-manifests.mjs in ${HOME}; edit it there.
pkgname=vilauncher-bin
pkgver=${version}
pkgrel=1
pkgdesc="${DESC}"
arch=('x86_64')
url="${HOME}"
license=('${LICENSE}')
depends=('webkit2gtk-4.1' 'gtk3' 'cairo' 'gdk-pixbuf2' 'glib2' 'libsoup3' 'openssl' 'hicolor-icon-theme')
optdepends=('git: install and update projects'
            'rustup: build Rust projects'
            'gcc: build Rust projects'
            'steam: play Windows builds through Proton')
provides=('vilauncher')
conflicts=('vilauncher')
options=('!strip' '!debug')
source=("${HOME}/releases/download/v\${pkgver}/${debName}")
sha256sums=('${deb.sha256}')

package() {
  bsdtar -xf data.tar.* -C "\${pkgdir}"
}
`;

  const srcinfo = `pkgbase = vilauncher-bin
\tpkgdesc = ${DESC}
\tpkgver = ${version}
\tpkgrel = 1
\turl = ${HOME}
\tarch = x86_64
\tlicense = ${LICENSE}
\tdepends = webkit2gtk-4.1
\tdepends = gtk3
\tdepends = cairo
\tdepends = gdk-pixbuf2
\tdepends = glib2
\tdepends = libsoup3
\tdepends = openssl
\tdepends = hicolor-icon-theme
\toptdepends = git: install and update projects
\toptdepends = rustup: build Rust projects
\toptdepends = gcc: build Rust projects
\toptdepends = steam: play Windows builds through Proton
\tprovides = vilauncher
\tconflicts = vilauncher
\toptions = !strip
\toptions = !debug
\tsource = ${download(deb.name)}
\tsha256sums = ${deb.sha256}

pkgname = vilauncher-bin
`;

  return {
    'bucket/vilauncher.json': scoop,
    'Casks/vilauncher.rb': cask,
    'packaging/aur/PKGBUILD': pkgbuild,
    'packaging/aur/.SRCINFO': srcinfo,
  };
}

if (process.argv[1]?.endsWith('package-manifests.mjs')) {
  const args = process.argv.slice(2);
  const outAt = args.indexOf('--out');
  const out = outAt >= 0 ? args[outAt + 1] : '.';
  const input = args.find((a, i) => !a.startsWith('--') && (outAt < 0 || i !== outAt + 1));
  if (!input || !out) {
    console.error('usage: node scripts/package-manifests.mjs <latest.json> [--out <repo root>]');
    process.exit(2);
  }
  const files = manifests(JSON.parse(readFileSync(input, 'utf8')));
  for (const [path, text] of Object.entries(files)) {
    const target = join(out, path);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, text);
    console.log(`wrote ${path}`);
  }
}
