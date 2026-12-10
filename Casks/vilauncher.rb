cask "vilauncher" do
  version "2.3.0"
  sha256 "a0c43a29dcc55ff49b4326951a4aeb45e4acccbab903713d83986e658e7e1d86"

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
