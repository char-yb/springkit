class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  version "0.4.7"
  license "MIT"

  os = OS.mac? ? "macos" : "linux"
  arch = Hardware::CPU.arm? ? "arm64" : "x86_64"
  platform = "#{os}-#{arch}"
  checksums = {
    "macos-arm64"  => "77fd120024611c83163586729bea164b16771e1ccdb965abafa6378caf8a27af",
    "macos-x86_64" => "2d1881571f7c0a95555c64881a98bb90723fe94b5fa66fca78563fe26518f22a",
    "linux-arm64"  => "edfbf61fd0456a70a38f06d1490c42f327c3177947875783c405d6d3f823e157",
    "linux-x86_64" => "d275ffa5a8018e89f81197a484f659daa21c0785092e71e645b75f6dacda2045",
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
