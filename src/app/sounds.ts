// The sounds Harness makes, made with Web Audio. Each starts now, on `ctx`.

const FIRST_HZ = 880;
const SECOND_HZ = 1175;
const SECOND_DELAY_S = 0.18;
const TONE_GAIN = 0.08;
const TONE_RISE_S = 0.01;
const TONE_FADE_S = 0.3;

const KNOCK_RISE_S = 0.002;
const KNOCK_DROP_S = 0.03;
// A knuckle on wood: a low thump, and a higher tap that fades sooner. Each drops in pitch as it is struck.
const KNOCK_PARTS = [
  { fromHz: 480, toHz: 220, gain: 0.3, fadeS: 0.14 },
  { fromHz: 1500, toHz: 900, gain: 0.1, fadeS: 0.04 },
];

function tone(ctx: BaseAudioContext, hz: number, at: number) {
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  osc.type = "sine";
  osc.frequency.value = hz;
  gain.gain.setValueAtTime(0, at);
  gain.gain.linearRampToValueAtTime(TONE_GAIN, at + TONE_RISE_S);
  gain.gain.linearRampToValueAtTime(0, at + TONE_RISE_S + TONE_FADE_S);
  osc.connect(gain).connect(ctx.destination);
  osc.start(at);
  osc.stop(at + TONE_RISE_S + TONE_FADE_S);
}

// A soft chime: one tone, or two with the second a step higher.
export function startChime(ctx: BaseAudioContext, times: 1 | 2) {
  const now = ctx.currentTime;
  tone(ctx, FIRST_HZ, now);
  if (times === 2) tone(ctx, SECOND_HZ, now + SECOND_DELAY_S);
}

// One knock on wood.
export function startKnock(ctx: BaseAudioContext) {
  const now = ctx.currentTime;
  for (const part of KNOCK_PARTS) {
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    const end = now + KNOCK_RISE_S + part.fadeS;
    osc.type = "sine";
    osc.frequency.setValueAtTime(part.fromHz, now);
    osc.frequency.exponentialRampToValueAtTime(part.toHz, now + KNOCK_DROP_S);
    gain.gain.setValueAtTime(0, now);
    gain.gain.linearRampToValueAtTime(part.gain, now + KNOCK_RISE_S);
    // An exponential ramp cannot reach 0; 0.001 is too quiet to hear.
    gain.gain.exponentialRampToValueAtTime(0.001, end);
    osc.connect(gain).connect(ctx.destination);
    osc.start(now);
    osc.stop(end);
  }
}
