# A live recording of the real tool on examples/basket; nothing here is scripted output.
#
#   cargo build --release
#   vhs docs/demo.tape        (run from the repository root on Linux, with BLOOD set and Clang installed)

Output docs/assets/demo.gif

Set Shell bash
Set Theme "Catppuccin Mocha"
Set FontSize 16
Set Width 1240
Set Height 580
Set Padding 24
Set Framerate 20
Set TypingSpeed 45ms

# Setup, hidden: the release build on PATH, a copy of the example so that the mistake stays out of the repository.
Hide
Type `export PATH="$PWD/target/release:$PATH" && rm -rf /tmp/blood-anything-demo && cp -r examples /tmp/blood-anything-demo && cd /tmp/blood-anything-demo && PS1='$ ' && clear`
Enter
Wait+Screen@20s /^\s*\$\s*$/
Sleep 500ms
Show

# 1. Every check, from a clean build.
Type "blood-anything -C basket gate"
Sleep 500ms
Enter
Wait+Screen@90s /PASS/
Sleep 1500ms
Screenshot docs/assets/demo-poster.png
Sleep 4500ms

# 2. A small mistake that the port's own test does not notice.
Type "clear"
Enter
Sleep 300ms
Type "# plant a mistake: round a tie up, where Python rounds it to even"
Enter
Type "sed -i 's/fixed_ties_even(e.1/fixed(e.1/' basket/port/src/port.blood"
Sleep 400ms
Enter
Sleep 600ms
Type "blood-anything -C basket build"
Sleep 400ms
Enter
Wait+Screen@90s /next:/
Sleep 1500ms

# The first two of the wrong answers; the full output has more of the same.
Type "blood-anything -C basket diff | sed -n 1,3p"
Sleep 500ms
Enter
Wait+Screen@90s /0.63 -> 0.62/
Sleep 7s
