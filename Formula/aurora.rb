class Aurora < Formula
  desc "Color-code and animate terminal command output"
  homepage "https://github.com/santiagoaraoz2001-sketch/aurora"
  version "0.1.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/santiagoaraoz2001-sketch/aurora/releases/download/v0.1.0/aurora-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_SHA256_AT_RELEASE_TIME"
    end
    on_intel do
      url "https://github.com/santiagoaraoz2001-sketch/aurora/releases/download/v0.1.0/aurora-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_SHA256_AT_RELEASE_TIME"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/santiagoaraoz2001-sketch/aurora/releases/download/v0.1.0/aurora-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_SHA256_AT_RELEASE_TIME"
    end
    on_intel do
      url "https://github.com/santiagoaraoz2001-sketch/aurora/releases/download/v0.1.0/aurora-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_SHA256_AT_RELEASE_TIME"
    end
  end

  def install
    bin.install "aurora"
  end

  test do
    output = shell_output("#{bin}/aurora --version")
    assert_match "aurora", output
  end
end
