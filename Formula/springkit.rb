class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  version "0.4.5"
  license "MIT"

  os = OS.mac? ? "macos" : "linux"
  arch = Hardware::CPU.arm? ? "arm64" : "x86_64"
  platform = "#{os}-#{arch}"
  checksums = {
    "macos-arm64"  => "e912c4d4c6d6d35769ee403b93a0e2a1c010c0ae4e2b5cf556fc7a69bdb07bb7",
    "macos-x86_64" => "360839f4e008cb2cdc9841d49d91eeb3224e1025becd5084d8d7257fc9dc9edc",
    "linux-arm64"  => "18c0f31bde5cdb32aaa2ea1fec425869be8e41df5cfd8e20746facb3d56575da",
    "linux-x86_64" => "9b21b75d61ec512cc158c285dad67b85fc5b72a16576ad71a7da533f7abab9b2",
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
