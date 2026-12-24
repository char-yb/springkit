class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  url "https://github.com/char-yb/springkit/archive/refs/tags/v0.1.5.tar.gz"
  version "0.1.5"
  sha256 "211f43ce37b41acc169cff3272dc4f45d5e5b116fbdd57f0a47dfbc591f2cc66"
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
