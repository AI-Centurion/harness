An agent left work in the working tree {{tree}} of {{repository}}, and nobody had touched it for 3 hours. {{verdict}} Harness saved the work and freed the tree: {{place}}.

{{item}}

Settle with the user what happens to it:
- Read the saved work and compare it with the default branch as it is on GitHub now.
- Tell the user in a few sentences what the work does, what the default branch lacks without it, and what you recommend.
- Then ask in one AskUserQuestion question whether to finish it in a pull request or delete it. Change and delete nothing before the answer.
- To finish it, take a working tree, bring the saved work into it and open a pull request. Once the work is on a pushed branch, or when the user chooses to delete it, delete the saved copy named above and nothing else. Find a stash by its commit, as its number changes when others stash.
