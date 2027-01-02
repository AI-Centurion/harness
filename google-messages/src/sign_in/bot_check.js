// Google's bot check (PROTOCOL.md section 5). Harness runs this expression in its sign-in window at
// messages.google.com. Its value is a promise of a plain object, described in HARNESS-EXCHANGE.md section 6:
// {answer, salt, headers} when the check worked, or {failure} when it did not.
(() => {
  const SECONDS_ALLOWED = 25;
  const SWITCH_WITH_REQUEST_KEY = "E7HgEf";
  const CHALLENGE_ADDRESS = "https://waa-pa.googleapis.com/$rpc/google.internal.waa.v1.Waa/Create";
  const CHALLENGE_REQUEST_HEADERS = {
    "Content-Type": "application/json+protobuf",
    "X-Goog-Api-Key": "AIzaSyBGb5fGAyC-pRcRU6MUHb__b_vKha71HRE",
    "X-User-Agent": "grpc-web-javascript/0.1",
  };
  const doNothing = () => {};

  // Step 1: the account's email address and the challenge request key, from the configuration in array form.
  async function readAccountConfiguration() {
    let configuration;
    try {
      configuration = JSON.parse(document.body.innerText);
    } catch {
      const reply = await fetch("/web/config", { credentials: "include" });
      configuration = await reply.json();
    }
    const email = configuration?.[4]?.[1];
    const switches = configuration?.[3]?.[0] ?? [];
    const requestKeySwitch = switches.find((entry) => entry?.[0] === SWITCH_WITH_REQUEST_KEY);
    const requestKey = requestKeySwitch?.[1]?.[2];
    if (!email) throw new Error("the configuration has no email address");
    if (!requestKey) throw new Error("the configuration has no challenge request key");
    return { email, requestKey };
  }

  // Step 2: ask Google for a challenge.
  async function askForChallenge(requestKey) {
    const reply = await fetch(CHALLENGE_ADDRESS, {
      method: "POST",
      headers: CHALLENGE_REQUEST_HEADERS,
      body: JSON.stringify([requestKey]),
    });
    if (!reply.ok) throw new Error(`the challenge request got HTTP ${reply.status}`);
    const [openChallenge, hiddenChallenge] = await reply.json();
    if (openChallenge) return openChallenge;
    if (typeof hiddenChallenge === "string") return revealChallenge(hiddenChallenge);
    throw new Error("the challenge answer holds no challenge");
  }

  // Step 3: a hidden challenge is base64 of UTF-8 JSON with 97 taken off each byte.
  function revealChallenge(hiddenChallenge) {
    const shiftedBytes = Uint8Array.from(atob(hiddenChallenge), (letter) => letter.charCodeAt(0));
    const jsonBytes = shiftedBytes.map((byte) => (byte + 97) % 256);
    return JSON.parse(new TextDecoder().decode(jsonBytes));
  }

  // Step 5: the interpreter script, unless the page already has it. The page may require Trusted Types.
  function loadInterpreter(address, globalName) {
    if (window[globalName]) return Promise.resolve();
    return new Promise((resolve, reject) => {
      const scriptElement = document.createElement("script");
      const trustedTypes = window.trustedTypes;
      scriptElement.src = trustedTypes
        ? trustedTypes.createPolicy("harness-bot-check", { createScriptURL: (url) => url }).createScriptURL(address)
        : address;
      scriptElement.onload = () => resolve();
      scriptElement.onerror = () => reject(new Error("the interpreter script did not load"));
      document.head.appendChild(scriptElement);
    });
  }

  // Steps 4 to 6: run the challenge's program and get the function that makes tokens.
  async function startChallengeProgram(challenge) {
    const interpreterAddress = new URL(challenge[2][3], "https://www.google.com").href;
    const programText = challenge[4];
    const globalName = challenge[5];
    await loadInterpreter(interpreterAddress, globalName);
    const interpreter = window[globalName];
    if (!interpreter) throw new Error("the interpreter did not create its global object");
    return new Promise((receiveTokenMaker) => {
      interpreter.a(programText, receiveTokenMaker, true, undefined, doNothing, [[], []], undefined, false, [doNothing, doNothing, doNothing, doNothing]);
    });
  }

  async function sha256Hex(text) {
    const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
    return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
  }

  // Steps 7 to 9: a fresh salt, and the token for this account and salt.
  async function makeToken(tokenMaker, email) {
    const salt = crypto.randomUUID().toUpperCase();
    const selfId = await sha256Hex(email + salt);
    const hashedSalt = await sha256Hex(salt);
    const token = await new Promise((receiveToken) => {
      tokenMaker(receiveToken, [{ selfId, salt: hashedSalt }]);
    });
    return { token: String(token), salt };
  }

  // Step 10: this browser's own headers, to sign in again as the same browser.
  function browserHeaders() {
    const hints = navigator.userAgentData;
    const brandList = (hints?.brands ?? []).map(({ brand, version }) => `"${brand}";v="${version}"`).join(", ");
    return {
      "user-agent": navigator.userAgent,
      "sec-ch-ua": brandList,
      "sec-ch-ua-mobile": hints ? (hints.mobile ? "?1" : "?0") : "",
      "sec-ch-ua-platform": hints ? `"${hints.platform}"` : "",
    };
  }

  async function runBotCheck() {
    const { email, requestKey } = await readAccountConfiguration();
    const challenge = await askForChallenge(requestKey);
    const tokenMaker = await startChallengeProgram(challenge);
    const { token, salt } = await makeToken(tokenMaker, email);
    return { answer: token, salt, headers: browserHeaders() };
  }

  // Fails `work` once the time allowed is over, and stops the timer as soon as `work` settles.
  function withinTimeAllowed(work) {
    let timer;
    const timeOver = new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error(`no answer within ${SECONDS_ALLOWED} seconds`)), SECONDS_ALLOWED * 1000);
    });
    return Promise.race([work, timeOver]).finally(() => clearTimeout(timer));
  }

  return withinTimeAllowed(runBotCheck()).catch((problem) => ({ failure: String(problem?.message ?? problem) }));
})()
