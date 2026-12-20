// The loader's own page, while the app is not running: a message, or the form where an invited person types a name.

export function show(title, text) {
  const main = document.getElementById("loader");
  main.replaceChildren(Object.assign(document.createElement("h1"), { textContent: title }), Object.assign(document.createElement("p"), { textContent: text }));
}

// Resolves with the name the invited person types; `saved` is the name they gave before, if any.
export function askName(saved) {
  const form = document.getElementById("name");
  const input = form.elements.namedItem("person");
  input.value = saved ?? "";
  form.hidden = false;
  document.getElementById("loader").hidden = true;
  return new Promise((resolve) => {
    form.onsubmit = (e) => {
      e.preventDefault();
      const name = input.value.trim();
      if (!name) return;
      form.hidden = true;
      document.getElementById("loader").hidden = false;
      resolve(name);
    };
  });
}
