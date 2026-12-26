# The source of this file is packaging/homebrew/mailbox.rb in https://github.com/ya-hitho/mailbox.
# packaging/publish-manifest.sh sets the version and the checksums for a release.
cask "mailbox" do
  arch arm: "arm64", intel: "x86_64"

  version "@VERSION@"
  sha256 arm:   "@SHA_macos-arm64@",
         intel: "@SHA_macos-x86_64@"

  url "https://github.com/ya-hitho/mailbox/releases/download/v#{version}/Mailbox-#{version}-macos-#{arch}.dmg"
  name "Mailbox"
  desc "Hyper fast email client for the modern human, written in Rust"
  homepage "https://mailbox.email/"

  livecheck do
    url :url
    strategy :github_latest
  end

  # The app updates itself (Velopack).
  auto_updates true
  depends_on macos: :sequoia

  app "Mailbox.app"

  zap trash: [
    "~/.mailbox",
    "~/Library/Saved Application State/email.mailbox.Mailbox.savedState",
  ]

  caveats <<~EOS
    Mailbox is not yet notarized by Apple. The first time you open it, macOS stops it:
    open System Settings > Privacy & Security and click "Open Anyway".
    See https://github.com/ya-hitho/mailbox/blob/main/docs/install.md
  EOS
end
