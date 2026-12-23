class Springkit < Formula
  desc "Terminal project generator for Spring Initializr"
  homepage "https://github.com/char-yb/springkit"
  url "https://github.com/char-yb/springkit/archive/b4d44fd1a711ef2818a1e2d85347a8615a93ba01.tar.gz"
  version "0.1.0"
  sha256 "9539c69f8e397d5c6d675bdf97e55c47040a0a3c28618405ec33f189caffcba1"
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
