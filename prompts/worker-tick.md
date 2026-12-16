## Ticking the brief's boxes
- If the brief lists pieces of work as `- [ ]` boxes, then after every commit, tick each box the committed work now meets: `harness-command item tick <item number> "<box text>"`, with the item number your message gives. It ticks the one box whose text matches and fails when none or several match.
- If it fails with "Could not", run it again with the Bash sandbox turned off.
