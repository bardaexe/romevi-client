cask "vilauncher" do
  version "2.5.0"
  sha256 "abc66d0fbf450420da92187dd713deff6e879054bc6ca63b465559dd1d1234de"

  url "https://github.com/dazacode/vilauncher/releases/download/v#{version}/VILauncher_#{version}_universal.dmg"
  name "VILauncher"
  desc "Community launcher for VIctory-based game projects"
  homepage "https://github.com/dazacode/vilauncher"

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
