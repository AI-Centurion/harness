---
name: mockup
description: In a conversation, agree a mockup of a new UI feature or a visible redesign with the user before it is queued or built.
---

Agree a mockup with the user before the feature is queued or built.

1. Make one HTML file in the app's own look, with made-up data. Show the user a picture and change it until they agree. Until then, run no tests or builds and commit nothing.
2. Push the file and its picture to a branch of their own, such as `mockup/<short-name>`, with no pull request. Keep the branch until the feature is done.
3. Queue the feature, naming the repository, branch, commit and file paths of the agreed mockup.
