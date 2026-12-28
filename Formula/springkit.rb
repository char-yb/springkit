class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  version "0.4.8"
  license "MIT"

  os = OS.mac? ? "macos" : "linux"
  arch = Hardware::CPU.arm? ? "arm64" : "x86_64"
  platform = "#{os}-#{arch}"
  checksums = {
    "macos-arm64"  => "180b1361a5211eda277933c594a622cdcb76d96c6dffa174cbd0fc69b8909c4e",
    "macos-x86_64" => "051168d7f29097a2b910be639166f6a494f81b1a1fea0cdc44ea73649da0f5c9",
    "linux-arm64"  => "9c5722172ba753a23d585b7264b900ccb46bd0c0de1fc990a77c18ba116e1b4b",
    "linux-x86_64" => "3079d7409478ce479d200f8b18205fe950db9b3590039006b5e084c137d28ebd",
  }

  url "https://github.com/char-yb/springkit/releases/download/v#{version}/springkit-#{platform}", using: :nounzip
  sha256 checksums.fetch(platform)

  def install
    bin.install File.basename(stable.url) => "springkit"
    chmod 0755, bin/"springkit"
  end

  def caveats
    <<~EOS
      Get started: springkit init
      Update later: springkit update
    EOS
  end

  test do
    assert_equal "springkit #{version}", shell_output("#{bin}/springkit --version").strip
    assert_match "springkit init", shell_output(bin/"springkit")
    assert_match "parent folder", shell_output("#{bin}/springkit init --help")
  end
end
