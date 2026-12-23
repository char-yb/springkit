class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  url "https://github.com/char-yb/springkit/archive/refs/tags/v0.1.2.tar.gz"
  version "0.1.2"
  sha256 "14316de4d1df6b34e5f76a3c7b30030a8dbc36dd10e208c53095854825d8f3c0"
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
