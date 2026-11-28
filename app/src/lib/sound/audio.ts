// Звуки интерфейса и генеративный эмбиент на Web Audio (как в Patina OS).
// AudioContext создаётся только после первого ввода и усыпляется вместе с лаунчером.

export type Sfx = 'move' | 'select' | 'back' | 'open' | 'close' | 'page' | 'on' | 'off' | 'error' | 'notify' | 'copy' | 'launch' | 'ready' | 'wake' | 'sleep';

class Audio {
  #ac: AudioContext | null = null;
  #sfx!: GainNode;
  #mus!: GainNode;
  #padLp!: BiquadFilterNode;
  #dly!: DelayNode;
  #noise: AudioBuffer | null = null;
  #musT: ReturnType<typeof setInterval> | null = null;
  #lastMove = 0;
  #step = 0;

  sfxOn = true;
  sfxVol = 0.6;
  musicOn = false;
  musicVol = 0.35;
  asleep = false;

  /** Вызывать из обработчика ввода: браузер разрешает звук только после жеста. */
  unlock() {
    if (this.#ac) {
      if (this.#ac.state === 'suspended' && !this.asleep) void this.#ac.resume();
      return;
    }
    try {
      const ac = new AudioContext({ latencyHint: 'interactive' });
      this.#ac = ac;
      const comp = ac.createDynamicsCompressor();
      comp.connect(ac.destination);
      const lp = ac.createBiquadFilter();
      lp.type = 'lowpass';
      lp.frequency.value = 7800;
      lp.connect(comp);
      this.#sfx = ac.createGain();
      this.#sfx.connect(lp);
      this.#mus = ac.createGain();
      this.#mus.gain.value = 0.0001;
      this.#mus.connect(comp);
      this.#padLp = ac.createBiquadFilter();
      this.#padLp.type = 'lowpass';
      this.#padLp.frequency.value = 950;
      this.#padLp.connect(this.#mus);
      this.#dly = ac.createDelay(1);
      this.#dly.delayTime.value = 0.42;
      const fb = ac.createGain();
      fb.gain.value = 0.36;
      this.#dly.connect(fb);
      fb.connect(this.#dly);
      this.#dly.connect(this.#mus);
      this.syncMusic();
    } catch {
      this.#ac = null;
    }
  }

  #tone(f: number, t: number, d: number, type: OscillatorType, g: number, slide?: number, dest?: AudioNode) {
    const ac = this.#ac!;
    const o = ac.createOscillator();
    const e = ac.createGain();
    o.type = type;
    o.frequency.setValueAtTime(f, t);
    if (slide) o.frequency.exponentialRampToValueAtTime(slide, t + d);
    e.gain.setValueAtTime(0.0001, t);
    e.gain.exponentialRampToValueAtTime(Math.max(g, 0.0002), t + 0.012);
    e.gain.exponentialRampToValueAtTime(0.0001, t + d);
    o.connect(e);
    e.connect(dest ?? this.#sfx);
    o.start(t);
    o.stop(t + d + 0.05);
  }

  #noiseHit(t: number, d: number, f1: number, f2: number, g: number) {
    const ac = this.#ac!;
    if (!this.#noise) {
      const b = ac.createBuffer(1, ac.sampleRate, ac.sampleRate);
      const ch = b.getChannelData(0);
      for (let i = 0; i < ch.length; i++) ch[i] = Math.random() * 2 - 1;
      this.#noise = b;
    }
    const src = ac.createBufferSource();
    src.buffer = this.#noise;
    const bp = ac.createBiquadFilter();
    bp.type = 'bandpass';
    bp.Q.value = 1.2;
    bp.frequency.setValueAtTime(f1, t);
    bp.frequency.exponentialRampToValueAtTime(f2, t + d);
    const e = ac.createGain();
    e.gain.setValueAtTime(0.0001, t);
    e.gain.exponentialRampToValueAtTime(g, t + d * 0.35);
    e.gain.exponentialRampToValueAtTime(0.0001, t + d);
    src.connect(bp);
    bp.connect(e);
    e.connect(this.#sfx);
    src.start(t);
    src.stop(t + d + 0.05);
  }

  play(n: Sfx, force = false) {
    const ac = this.#ac;
    if (!ac || this.asleep || ac.state !== 'running' || (!force && !this.sfxOn) || this.sfxVol <= 0) return;
    const now = performance.now();
    if (n === 'move') {
      if (now - this.#lastMove < 45) return;
      this.#lastMove = now;
    }
    const t = ac.currentTime + 0.005;
    this.#sfx.gain.setValueAtTime(Math.max(0.0001, this.sfxVol), t);
    const T = this.#tone.bind(this);
    try {
      switch (n) {
        case 'move':
          T(1240 + Math.random() * 40, t, 0.05, 'sine', 0.04, 1020);
          break;
        case 'select':
          T(659, t, 0.14, 'triangle', 0.08);
          T(988, t + 0.05, 0.22, 'triangle', 0.07);
          T(1976, t + 0.05, 0.16, 'sine', 0.015);
          break;
        case 'back':
          T(784, t, 0.09, 'triangle', 0.07);
          T(523, t + 0.05, 0.16, 'triangle', 0.06);
          break;
        case 'open':
          this.#noiseHit(t, 0.3, 420, 2600, 0.04);
          T(880, t + 0.04, 0.24, 'sine', 0.035, 1175);
          break;
        case 'close':
          this.#noiseHit(t, 0.24, 2400, 420, 0.035);
          T(1046, t, 0.18, 'sine', 0.03, 784);
          break;
        case 'page':
          this.#noiseHit(t, 0.32, 260, 1800, 0.03);
          T(392, t, 0.34, 'sine', 0.035, 523);
          break;
        case 'on':
          T(1046, t, 0.06, 'square', 0.02);
          T(1568, t + 0.045, 0.08, 'square', 0.016);
          break;
        case 'off':
          T(1568, t, 0.06, 'square', 0.018);
          T(1046, t + 0.045, 0.08, 'square', 0.016);
          break;
        case 'error':
          T(233, t, 0.15, 'sawtooth', 0.03);
          T(185, t + 0.12, 0.22, 'sawtooth', 0.03);
          break;
        case 'notify':
          [1047, 1568, 2093].forEach((f, i) => T(f, t + i * 0.1, 0.8, 'sine', 0.04));
          break;
        case 'copy':
          T(1760, t, 0.05, 'sine', 0.04);
          T(2349, t + 0.05, 0.08, 'sine', 0.035);
          break;
        case 'launch':
          [262, 330, 392, 523, 659, 784, 1046].forEach((f, i) => T(f, t + i * 0.07, 1.6, 'triangle', 0.04));
          this.#noiseHit(t, 1.5, 160, 5200, 0.04);
          break;
        case 'ready':
          [523, 784, 1047, 1568].forEach((f, i) => T(f, t + i * 0.08, 1, 'sine', 0.045));
          break;
        case 'wake':
          T(392, t, 0.5, 'sine', 0.04, 523);
          T(784, t + 0.12, 0.6, 'sine', 0.03);
          break;
        case 'sleep':
          T(784, t, 0.5, 'sine', 0.035, 523);
          T(392, t + 0.15, 0.8, 'sine', 0.035, 262);
          break;
      }
    } catch {
      /* звук не критичен */
    }
  }

  #mf(m: number) {
    return 440 * Math.pow(2, (m - 69) / 12);
  }
  #pad(f: number, t: number, d: number) {
    const ac = this.#ac!;
    [0, 4, -4].forEach((det, i) => {
      const o = ac.createOscillator();
      const e = ac.createGain();
      o.type = i === 0 ? 'sine' : 'triangle';
      o.frequency.value = f;
      o.detune.value = det;
      e.gain.setValueAtTime(0.0001, t);
      e.gain.linearRampToValueAtTime(i === 0 ? 0.05 : 0.018, t + 2.4);
      e.gain.linearRampToValueAtTime(i === 0 ? 0.04 : 0.014, t + d - 2);
      e.gain.linearRampToValueAtTime(0.0001, t + d + 1.5);
      o.connect(e);
      e.connect(this.#padLp);
      o.start(t);
      o.stop(t + d + 1.6);
    });
  }
  #pluck(f: number, t: number) {
    const ac = this.#ac!;
    const o = ac.createOscillator();
    const e = ac.createGain();
    o.type = 'sine';
    o.frequency.value = f;
    e.gain.setValueAtTime(0.0001, t);
    e.gain.exponentialRampToValueAtTime(0.05, t + 0.01);
    e.gain.exponentialRampToValueAtTime(0.0001, t + 1.8);
    o.connect(e);
    e.connect(this.#mus);
    e.connect(this.#dly);
    o.start(t);
    o.stop(t + 1.9);
  }

  /** Включить или остановить эмбиент по текущим флагам. Таймер есть только пока музыка звучит. */
  syncMusic() {
    const ac = this.#ac;
    if (!ac) return;
    const want = this.musicOn && this.musicVol > 0 && !this.asleep;
    this.#mus.gain.setTargetAtTime(want ? Math.max(0.0001, this.musicVol * 0.9) : 0.0001, ac.currentTime, want ? 1.2 : 0.4);
    if (want && !this.#musT) {
      const chords = [
        [48, 55, 64, 71],
        [45, 52, 60, 67],
        [41, 48, 57, 64],
        [43, 50, 55, 62],
      ];
      const scale = [72, 74, 76, 79, 81, 84, 86];
      const play = () => {
        if (!this.#ac || this.#ac.state !== 'running') return;
        const t = this.#ac.currentTime + 0.05;
        const ch = chords[this.#step++ % 4];
        ch.forEach((m) => this.#pad(this.#mf(m), t, 7.4));
        for (let j = 0; j < 3; j++) if (Math.random() < 0.65) this.#pluck(this.#mf(scale[Math.floor(Math.random() * scale.length)]), t + 0.8 + j * 2.1 + Math.random() * 0.6);
      };
      play();
      this.#musT = setInterval(play, 7000);
    } else if (!want && this.#musT) {
      clearInterval(this.#musT);
      this.#musT = null;
    }
  }

  /** Сон: глушим музыку, останавливаем таймер и усыпляем AudioContext (CPU ≈ 0). */
  setAsleep(v: boolean) {
    this.asleep = v;
    this.syncMusic();
    const ac = this.#ac;
    if (!ac) return;
    if (v) setTimeout(() => this.asleep && ac.state === 'running' && void ac.suspend(), 450);
    else if (ac.state === 'suspended') void ac.resume();
  }
}

export const audio = new Audio();
export const sfx = (n: Sfx, force = false) => audio.play(n, force);
