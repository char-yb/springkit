class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  version "0.4.3"
  license "MIT"

  os = OS.mac? ? "macos" : "linux"
  arch = Hardware::CPU.arm? ? "arm64" : "x86_64"
  platform = "#{os}-#{arch}"
  checksums = {
    "macos-arm64"  => "b8294cfa2d15daa2b40e2999bcf933a43c699763e1214d86159f4ce901d46bd7",
    "macos-x86_64" => "0cf2d1a9f181a07695863e476ee363d72b32f328153246dfb835afcf0603b250",
    "linux-arm64"  => "c3868aa618a5f5ccf1e062d9d51f3a52c0f4980d29db0a544b16cd6d9959cbfd",
    "linux-x86_64" => "0df68a481a9da7ef492620b8cd34f0845e287664744c1b597798ae2894bd0a41",
  }

  url "https://github.com/char-yb/springkit/releases/download/v#{version}/springkit-#{platform}", using: :nounzip
  sha256 checksums.fetch(platform)

  def install
    bin.install File.basename(stable.url) => "springkit"
    chmod 0755, bin/"springkit"
  end

  test do
    assert_equal "springkit #{version}", shell_output("#{bin}/springkit --version").strip
    assert_match "springkit init", shell_output(bin/"springkit")
    assert_match "parent folder", shell_output("#{bin}/springkit init --help")
  end
end
