class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  version "0.4.9"
  license "MIT"

  os = OS.mac? ? "macos" : "linux"
  arch = Hardware::CPU.arm? ? "arm64" : "x86_64"
  platform = "#{os}-#{arch}"
  checksums = {
    "macos-arm64"  => "e2f36864ada891c3673a31849034c018b415605e6f1c9bc5c0628813f08fe968",
    "macos-x86_64" => "00c41d3ee6b65edc6b88d47ec1f2fa9279a91530eff8071f72db7e25f888354d",
    "linux-arm64"  => "4e7a6dff874d1e1f46ab371c6b5a13161dba77a40e84338d42301046a218c893",
    "linux-x86_64" => "ae1370556ba3225618c2bedeb450a8c3ded132bfd5f182f7d216d159e4cd8354",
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
