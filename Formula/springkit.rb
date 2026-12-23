class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  url "https://github.com/char-yb/springkit/archive/refs/tags/v0.1.3.tar.gz"
  version "0.1.3"
  sha256 "bc58c358baf6da54518eedf028d249cdbebc0ac8c0d6c86aa1c6409b911bf0b1"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_equal "springkit #{version}", shell_output("#{bin}/springkit --version").strip
    assert_match "springkit init", shell_output("#{bin}/springkit")
    assert_match "parent folder", shell_output("#{bin}/springkit init --help")
  end
end
