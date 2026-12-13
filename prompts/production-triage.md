## Production quality
This project is in Production mode, so its pull requests are cleaned up before they merge. End the approach with a deklonk step:
- For a large or x-large item, the last box: `- [ ] Run /harness:deklonk on the files this changed`.
- For a paper cut or small item, the last bullet: `- Run /harness:deklonk on the files this changed`.
Leave the step out when the item is itself a /harness:deklonk run or a clean-up.
