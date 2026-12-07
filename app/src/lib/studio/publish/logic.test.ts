import { describe, expect, it } from "vitest";
import {
  actionLabel,
  bytes,
  changedKeys,
  duration,
  keyLabel,
  optionsSummary,
  pagesFromText,
  pagesToText,
  planGroups,
  steps,
  trialFor,
  trialText,
  validAddress,
  validVersion,
} from "./logic";
import { mockOverview, mockDiagnosis, mockPlan } from "./mock";
import type { Overview } from "./types";

describe("studio publish logic", () => {
  it("formats sizes and durations", () => {
    expect(bytes(0)).toBe("0 КБ");
    expect(bytes(612 * 1024 * 1024)).toBe("612 МБ");
    expect(bytes(1.4 * 1024 ** 3)).toBe("1,4 ГБ");
    expect(duration(108)).toBe("1 мин 48 с");
    expect(duration(30)).toBe("30 с");
    expect(duration(120)).toBe("2 мин");
  });

  it("builds the release path and locks release on fatal", () => {
    const o = mockOverview();
    const d = mockDiagnosis(o.fingerprint);
    const s = steps(o, d);
    expect(s.map((x) => x.state)).toEqual([
      "done",
      "current",
      "todo",
      "locked",
    ]);
    expect(s[1].text).toContain("1 ошибка");
    const clean = {
      ...d,
      findings: d.findings.filter((f) => f.severity !== "fatal"),
    };
    expect(steps(o, clean)[3].state).not.toBe("locked");
  });

  it("marks version done only when nothing changed since release", () => {
    const o: Overview = { ...mockOverview() };
    o.lastRelease = { ...o.lastRelease!, fingerprint: o.fingerprint };
    expect(steps(o, null)[2].state).toBe("done");
  });

  it("picks the trial of the current build", () => {
    const o = mockOverview();
    expect(trialFor(o.state.trials, o.fingerprint)).toBeNull();
    expect(trialFor(o.state.trials, "old-fp")?.reachedMenu).toBe(true);
    expect(trialText(null)).toContain("ещё не запускали");
    expect(trialText(trialFor(o.state.trials, "old-fp"))).toContain(
      "1 мин 48 с",
    );
  });

  it("labels keys", () => {
    expect(keyLabel("key.keyboard.z")).toBe("Z");
    expect(keyLabel("key.mouse.left")).toBe("ЛКМ");
    expect(keyLabel("key.keyboard.left.shift")).toBe("Shift");
    expect(actionLabel("key_key.swapOffhand")).toBe("Сменить руку");
    expect(actionLabel("key_key.jei.showRecipe")).toBe("jei: showRecipe");
    expect(
      changedKeys([
        ["key_key.jump", "key.keyboard.space"],
        ["key_key.zoom", "key.keyboard.z"],
        ["key_key.hotbar.1", "key.keyboard.1"],
      ]),
    ).toEqual([["key_key.zoom", "key.keyboard.z"]]);
  });

  it("groups export plan with blockers first", () => {
    const g = planGroups(mockPlan("modrinth"));
    expect(g[0].decision).toBe("blocked");
    expect(g.map((x) => x.decision)).toContain("link");
  });

  it("book pages round trip and validation", () => {
    expect(pagesFromText("Привет\n---\nВторая\n\n---\n")).toEqual([
      "Привет",
      "Вторая",
    ]);
    expect(pagesFromText(pagesToText(["a", "b"]))).toEqual(["a", "b"]);
    expect(validAddress("hub.playvorda.ru:25565")).toBe(true);
    expect(validAddress("bad address")).toBe(false);
    expect(validVersion("1.3.0")).toBe(true);
    expect(validVersion("v1")).toBe(false);
  });

  it("release step mentions the VORDA catalog only with the stage-2 flag", () => {
    const o = mockOverview();
    expect(steps(o, null)[3].text).not.toContain("Каталог");
    expect(steps(o, null, true)[3].text).toContain("Каталог VORDA");
  });

  it("summarises newcomer options like the player sees them", () => {
    const rows = Object.fromEntries(
      optionsSummary(
        'renderDistance:10\nsimulationDistance:8\ngraphicsMode:1\nlang:ru_ru\nautoJump:false\nsoundCategory_music:0.4\nkey_key.zoom:key.keyboard.z\nresourcePacks:["vanilla","file/vorda_studio_menu.zip","file/Faithful.zip"]\n',
      ),
    );
    expect(rows["Дальность"]).toBe("10 чанков · симуляция 8");
    expect(rows["Графика"]).toBe("Детальная");
    expect(rows["Язык"]).toBe("Русский");
    expect(rows["Музыка"]).toBe("40 %");
    expect(rows["Клавиши"]).toBe("1 — как у автора");
    expect(rows["Ресурспаки"]).toBe("меню сборки, Faithful");
    expect(
      Object.fromEntries(optionsSummary("fancyGraphics:false\n"))["Язык"],
    ).toBe("как в игре — английский");
  });
});
