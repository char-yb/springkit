class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  url "https://github.com/char-yb/springkit/archive/refs/tags/v0.1.4.tar.gz"
  version "0.1.4"
  sha256 "2eb63fcc874daeab20f49f0a6fe3022024499551b3f59d0511b5e89f8cfd5b43"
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
