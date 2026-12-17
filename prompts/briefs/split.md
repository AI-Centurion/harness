## Files

## Approach
Split the large files pull request #{{number}} ({{title}}) changed, before it merges. {{detached}}

List the files that pull request changed with `gh pr diff {{number}} --name-only`. For each source file over 100 lines that holds more than one concern, move each concern into a file of its own beside it, and update what imports it. Leave tests, generated files and data files alone, and a file that holds one concern however long it is. Move code without changing what it does: no renames beyond the new files' names, no other edits. Run the repository's checks after each split. The pull request's description lists each file split and the files it became, with their line counts. {{pr}}
