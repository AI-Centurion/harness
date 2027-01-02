// Google's bot check (PROTOCOL.md section 5), run by Harness on its sign-in page at messages.google.com. It resolves
// to {botguard_token}: a JSON string, {token, salt, user_agent, sec_ch_ua, sec_ch_ua_mobile, sec_ch_ua_platform} or
// {error}, which the helper reads back in `sign_in_check`.
(() => {
  const challengeAddress = "https://waa-pa.googleapis.com/$rpc/google.internal.waa.v1.Waa/Create";
  const challengeApiKey = "AIzaSyBGb5fGAyC-pRcRU6MUHb__b_vKha71HRE";
  const report = (value) => ({ botguard_token: JSON.stringify(value) });

  const readConfiguration = async () => {
    try {
      return JSON.parse(document.body.innerText);
    } catch {
      const answer = await fetch("/web/config", { credentials: "include" });
      return answer.json();
    }
  };

  const hiddenChallenge = (text) => {
    const bytes = Uint8Array.from(atob(text), (character) => (character.charCodeAt(0) + 97) % 256);
    return JSON.parse(new TextDecoder().decode(bytes));
  };

  const loadScript = (address) =>
    new Promise((resolve, reject) => {
      const element = document.createElement("script");
      let source = address;
      if (window.trustedTypes && window.trustedTypes.createPolicy) {
        try {
          source = window.trustedTypes.createPolicy("harness-bot-check", { createScriptURL: (url) => url }).createScriptURL(address);
        } catch {
          // The page allows no new policy: try the plain address.
        }
      }
      element.src = source;
      element.onload = resolve;
      element.onerror = () => reject(new Error("the check's script did not load"));
      document.head.appendChild(element);
    });

  const sha256Hex = async (text) => {
    const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
    return [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
  };

  const browserHints = () => {
    const hints = navigator.userAgentData;
    if (!hints) return { sec_ch_ua: "", sec_ch_ua_mobile: "", sec_ch_ua_platform: "" };
    return {
      sec_ch_ua: hints.brands.map((entry) => `"${entry.brand}";v="${entry.version}"`).join(", "),
      sec_ch_ua_mobile: hints.mobile ? "?1" : "?0",
      sec_ch_ua_platform: `"${hints.platform}"`,
    };
  };

  const check = async () => {
    const configuration = await readConfiguration();
    const email = configuration?.[4]?.[1];
    const switches = configuration?.[3]?.[0] ?? [];
    const challengeSwitch = switches.find((entry) => Array.isArray(entry) && entry[0] === "E7HgEf");
    const challengeRequestKey = challengeSwitch?.[1]?.[2];
    if (typeof email !== "string" || !email) throw new Error("the account configuration has no email address");
    if (typeof challengeRequestKey !== "string" || !challengeRequestKey) throw new Error("the account configuration has no challenge key");

    const created = await fetch(challengeAddress, {
      method: "POST",
      headers: { "Content-Type": "application/json+protobuf", "X-Goog-Api-Key": challengeApiKey, "X-User-Agent": "grpc-web-javascript/0.1" },
      body: JSON.stringify([challengeRequestKey]),
    }).then((answer) => answer.json());
    let challenge = created[0];
    if ((!challenge || challenge.length === 0) && typeof created[1] === "string") challenge = hiddenChallenge(created[1]);

    const interpreterAddress = new URL(challenge[2][3], "https://www.google.com").toString();
    const program = challenge[4];
    const interpreterName = challenge[5];
    if (!window[interpreterName]) await loadScript(interpreterAddress);
    const snapshot = await new Promise((resolve) =>
      window[interpreterName].a(program, resolve, true, undefined, () => {}, [[], []], undefined, false, [() => {}, () => {}, () => {}, () => {}]),
    );

    const salt = crypto.randomUUID().toUpperCase();
    const selfId = await sha256Hex(email + salt);
    const saltDigest = await sha256Hex(salt);
    const token = await new Promise((resolve) => snapshot(resolve, [{ selfId, salt: saltDigest }]));
    return { token: String(token), salt, user_agent: navigator.userAgent, ...browserHints() };
  };

  const timedOut = new Promise((resolve) => setTimeout(() => resolve({ error: "timed out" }), 25000));
  const checked = check().catch((error) => ({ error: String((error && error.message) || error) }));
  return Promise.race([checked, timedOut]).then(report);
})()
