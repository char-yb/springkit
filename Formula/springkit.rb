class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  version "0.4.6"
  license "MIT"

  os = OS.mac? ? "macos" : "linux"
  arch = Hardware::CPU.arm? ? "arm64" : "x86_64"
  platform = "#{os}-#{arch}"
  checksums = {
    "macos-arm64"  => "a60ab66ddb08e01991e7a165bdbea2de7f1deb162f87c59e843560737afbbeef",
    "macos-x86_64" => "06684fb93d2cfd37ea4a0368a76bff94c7b46e6b069b0e118a12fe5cabbe4d7d",
    "linux-arm64"  => "a9a59a1135c7b4833113ea2ef44800e486bfc17183441d2c56dfa4e8faf595ac",
    "linux-x86_64" => "9d743ff2e572f106edc19f84fe72d92490b7cd0b82b4e5ad69169a2e66a087fb",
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
