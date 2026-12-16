<!-- Sent by queue.rs `join_conflict`, after Harness's marker, to the running worker of a repository's conflict item
when another pull request there starts conflicting: the pull request joins the item instead of getting one of its
own. `{{base}}` names its base branch, when known; `{{tree}}` names its own working tree, or says to check its branch out in the worker's. -->
Pull request #{{number}} ({{title}}) now conflicts with its base branch too, and is added to this item: branch `{{branch}}`{{base}}, {{tree}}. Resolve its conflicts as you resolve the others, after the one you are on, and push. Your ticket lists it now. Once every pull request is resolved, write the report again, with `done` and #{{first}} as before, and say in it what you did on each pull request.
