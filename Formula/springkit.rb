class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  version "0.4.4"
  license "MIT"

  os = OS.mac? ? "macos" : "linux"
  arch = Hardware::CPU.arm? ? "arm64" : "x86_64"
  platform = "#{os}-#{arch}"
  checksums = {
    "macos-arm64"  => "4a216ffeac161b474fbe07313bc89ffe6fd60cb0e0ad969edc8e416d63365f6a",
    "macos-x86_64" => "3574e04c0976fdddc2a95d9acd6bc9943f851b25e7a9f4bb3eb4e7109307d2bd",
    "linux-arm64"  => "890f1519125bc9b190c9c3ad0f9ecdd71d86370b99c52502294c30ff3e962bf3",
    "linux-x86_64" => "cab4d9b23eaa2ec9dc5cb9ac4d33819cce2d5107faf86a71b6d49ab2f09e5fb1",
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
