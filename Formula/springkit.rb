class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  version "0.4.2"
  license "MIT"

  os = OS.mac? ? "macos" : "linux"
  arch = Hardware::CPU.arm? ? "arm64" : "x86_64"
  platform = "#{os}-#{arch}"
  checksums = {
    "macos-arm64"  => "d326c697f73e6c9e31518cd68125cf8f86dc0414249d2207577aa26a71a510c6",
    "macos-x86_64" => "017b407f08dc79eb8c0b2ba6de2056c2bd84704a225ac428c72ca6015da440ed",
    "linux-arm64"  => "3a4261707210ea0307c4feae664c0c77466d9592aaeeff0e4f51a855cf92760e",
    "linux-x86_64" => "e20f2176d92339a97487761d3b46f2b5ce248607da9ebfba159884b64e8354a9",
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
